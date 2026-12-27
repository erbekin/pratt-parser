use std::{fmt::{Debug, Display}, ops::AddAssign, rc::Rc};

use anyhow::{Context, bail};

use crate::{
    constbl::{ConstantId, ConstantTable}, expr::{BinOp, DefFuncState, DefVarState, Expr, UnaryOp}, token::{Token, Tokens}, value::Value
};

pub struct Parser<'c> {
    tokens: Tokens,
    tok_counter: usize,
    constant_tbl : &'c mut ConstantTable,
}
impl<'c> Parser<'c> {
    pub fn new(tokens: Tokens, constant_tbl : &'c mut ConstantTable) -> Self {
        Self {
            tokens,
            tok_counter: 0,
            constant_tbl
        }
    }

    pub fn parse(mut self) -> anyhow::Result<Expr> {
        let res = self.expr(0)?;
        // Check if we are at the end of the stream
        match self.next() {
            Some(Token::Eof) => Ok(res),
            Some(t) => Err(self.error(format!("unexpected token: {}", t))),
            None => Err(self.error("unexpected end of stream (missing EOF)")),
        }
    }

    pub fn parse_program(mut self) -> anyhow::Result<Vec<Expr>> {
        let mut exprs = Vec::new();
        loop {
            while let Some(true) = self.try_eat(|t| t == &Token::Semicolon) {}
            match self.peek() {
                Some(Token::Eof) | None => break,
                _ => {
                    let e = self.expr(0)?;
                    exprs.push(e);
                    let _ = self.try_eat(|t| t == &Token::Semicolon);
                }
            }
        }
        Ok(exprs)
    }

    // parse an expression with given limit
    fn expr(&mut self, limit: isize) -> anyhow::Result<Expr> {
        let mut left = Box::new(self.nud()?);
        // get lp of next token
        // next token should exists
        while self.peek().ok_or(self.error("unexpected eof"))?.lp() > limit {
            left = Box::new(self.led(*left)?);
        }
        Ok(*left)
    }

    // Null denotation
    fn nud(&mut self) -> anyhow::Result<Expr> {
        // For now, only the atoms can produce nud
        match self.next() {
            Some(Token::IntLiteral(t)) => Ok(Expr::Literal(Value::Int(t))),
            Some(Token::FloatLiteral(f)) => Ok(Expr::Literal(Value::Float(f))),
            Some(Token::StringLiteral { start, end }) => {
                let cid = self.intern(start + 1, end - 1)?;
                Ok(Expr::Literal(Value::String(cid)))
            }
            Some(Token::True) => Ok(Expr::Literal(Value::Bool(true))),
            Some(Token::False) => Ok(Expr::Literal(Value::Bool(false))),
            Some(Token::LParen) => {
                if matches!(self.look_ahead(0), Some(Token::RParen)) {
                    self.next();
                    return Ok(Expr::Literal(Value::Unit));
                }
                let e = self
                    .expr(Token::LParen.np())
                    .context(self.error("expect expression after '('"))?;
                self.consume_if(|t| t == &Token::RParen, self.error("expected right parent"))?;
                Ok(Expr::Grouping(Box::new(e)))
            }
            Some(Token::Minus) => {
                let e = self
                    .expr(Token::Minus.np())
                    .context(self.error("expect expression after unary minus '-'"))?;
                Ok(Expr::Unary(Box::new(e), UnaryOp::Neg))
            }
            Some(Token::Bang) => {
                let e = self
                    .expr(Token::Bang.np())
                    .context(self.error("expect expression after unary bang '!'"))?;
                Ok(Expr::Unary(Box::new(e), UnaryOp::Not))
            }
            Some(Token::Ident {start, end}) => {
                let const_id = self.intern(start, end)?;
                Ok(Expr::GetVar(const_id))},
            Some(Token::Echo) => {
                let e = self
                    .expr(Token::Echo.np())
                    .context(self.error("expect expression after echo"))?;
                println!("echo: {}", e);
                Ok(e)
            }
            Some(Token::Let) => {
                let Token::Ident{start, end} = self.consume_if(
                    |f| matches!(f, Token::Ident{start : _, end : _}),
                    self.error("expected identifier after let keyword"),
                )? else {
                    unreachable!("self.consume_if guaranntees this is ident token")
                };
                if let Some(true) = self.try_eat(|t| matches!(t, Token::LParen)) {
                    // deffunc expression
                    let func_name_id = self.intern(start, end)?;
                    let param_vec = self.parse_param_list()?;
                    Ok(Expr::DefFunc(DefFuncState::Unbodied(func_name_id, param_vec)))
                } else {
                    // def var expression
                    Ok(Expr::DefVar(crate::expr::DefVarState::Uninit(self.intern(start, end)?)))
                }
            }
            Some(Token::LBrace) => {
                self.parse_block_expr()
            }
            Some(Token::If) => {
                let cond_expr = self.expr(Token::If.np()).context(self.error("expected condition after 'if'"))?;
                self.consume_if(|t| t == &Token::LBrace, self.error("expected '{' after condition"))?;
                let if_body = self.parse_block_expr().context(self.error("expected body of if"))?;
                self.consume_if(|t| t == &Token::Else, self.error("expected 'else' after 'if'"))?;
                self.consume_if(|t| t == &Token::LBrace, self.error("expected '{' after 'else'"))?;
                let else_body = self.parse_block_expr().context(self.error("expected body of 'else'"))?;
                Ok(Expr::If(Box::new(cond_expr), Box::new(if_body), Box::new(else_body)))

            }
            Some(Token::While) => {
                let cond = self
                    .expr(Token::While.np())
                    .context(self.error("expected condition after 'while'"))?;
                let using = if self.try_eat(|t| t == &Token::Using) == Some(true) {
                    self.consume_if(
                        |t| t == &Token::LBrace,
                        self.error("expected '{' after 'using'"),
                    )?;
                    Some(
                        self.parse_block_items()
                            .context(self.error("expected block after 'using'"))?,
                    )
                } else {
                    None
                };
                self.consume_if(
                    |t| t == &Token::Do,
                    self.error("expected 'do' in while expression"),
                )?;
                self.consume_if(
                    |t| t == &Token::LBrace,
                    self.error("expected '{' after 'do'"),
                )?;
                let body = self
                    .parse_block_expr()
                    .context(self.error("expected body of 'while'"))?;
                Ok(Expr::While {
                    cond: Box::new(cond),
                    using,
                    body: Box::new(body),
                })
            }
            Some(t) => Err(self.error(format!("invalid nud token: {}", t))),

            None => Err(self.error("unexpected end of tokens")),
        }
    }

    fn led(&mut self, left: Expr) -> anyhow::Result<Expr> {
        let op = self.next().context(self.error("unexpected eof"))?;
        match &op {
            Token::Equal => {
                match left {
                    Expr::GetVar(ident) => Ok(Expr::SetVar(ident, Box::new(self.expr(op.rp())?))),
                    Expr::DefVar(state) => {
                        match state {
                            DefVarState::Uninit(ident) => {
                                Ok(Expr::DefVar(DefVarState::Init(ident, Box::new(self.expr(op.rp())?))))
                            }
                            _ => Err(self.error("'=' : cannot assign to a let expression")),
                        }
                    }
                    Expr::DefFunc(state) => {
                        match state {
                            DefFuncState::Unbodied(name, items) => {
                                Ok(Expr::DefFunc(DefFuncState::Bodied(name, items, Rc::new(self.expr(op.rp())?))))
                            },
                            DefFuncState::Bodied(_, _items, _expr) => Err(self.error("cannot assign to a function definition"))
                        }
                    }
                    _ => Err(self.error("'=': illegal assignment target"))
                }
            }
            Token::LParen => {
                let mut arg_list = Vec::new();
                if let Some(true) = self.try_eat(|t| t == &Token::RParen) {
                    return Ok(Expr::Call(Box::new(left), arg_list.into()));
                }
                arg_list.push(self.expr(op.rp())?);
                while let Some(true) = self.try_eat(|t| t == &Token::Comma) {
                    arg_list.push(self.expr(op.rp())?);
                }
                self.consume_if(|t| t == &Token::RParen, self.error("expected right paren after arg list"))?;
                Ok(Expr::Call(Box::new(left), arg_list.into()))
            }
            Token::Star => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Mul)),
            Token::Plus => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Add)),
            Token::Minus => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Sub)),
            Token::EqualEqual => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Eq)),
            Token::LessThan => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Lt)),
            Token::GreaterEqual => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Ge)),
            Token::LessEqual => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Le)),
            Token::GreaterThan => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Gt)),
            Token::BangEqual => Ok(Expr::Binary(Box::new(left), Box::new(self.expr(op.rp())?), BinOp::Neq)),
            o => bail!("invalid binary op: {}", o),
        }
    }
    /// Consume next token
    fn next(&mut self) -> Option<Token> {
        self.tokens.next().inspect(|_| self.tok_counter.add_assign(1))
    }
    fn look_ahead(&self, n: usize) -> Option<&Token> {
        self.tokens.lookahead(n)
    }
    // helper for peeking next token without consuming
    // equivalent of look_ahead(0)
    fn peek(&self) -> Option<&Token> {
        self.look_ahead(0)
    }

    /// tries to eat next token if f return true
    /// which indicates next token should be consumed.
    /// None indicates there is no next token.
    /// Some(false) indicates next token not matched
    /// Some(true) indicates next token matched and consumed.
    /// Otherwise, does nothing.
    fn try_eat<F : Fn(&Token) -> bool>(&mut self, f : F) -> Option<bool> {
        if f(self.look_ahead(0)?) {
            self.next(); // eat
            Some(true)
        } else {
            Some(false) // do nothing
        }
    }

    // if next token matches according to `f`,
    // this will return Ok(next_token),
    // otherwise Err returned (token is consumed too if not eof)
    fn consume_if<F: Fn(&Token) -> bool>(
        &mut self,
        f: F,
        e: anyhow::Error,
    ) -> anyhow::Result<Token> {
        match self.next().context(self.error("unexpected eof"))? {
            t if f(&t) => Ok(t),
            _ => Err(e),
        }
    }

    fn error<M>(&self, message: M) -> anyhow::Error
    where
        M: Send + Debug + Display + Sync + 'static,
    {
        anyhow::Error::msg(color_print::cformat!(
            "<red>ParseError at token {}:</> {}",
            self.tok_counter, message
        ))
    }

    fn parse_param_list(&mut self) -> anyhow::Result<Vec<ConstantId>> {
        let mut param_vec = Vec::new();
        // this if handles empty param list
        if let Some(true) = self.try_eat(|t| t == &Token::RParen) {
            return Ok(param_vec);
        }
        while let Some(Token::Ident{start, end}) = self.look_ahead(0) {
            param_vec.push(self.intern(*start, *end)?);
            self.next();
            if let Some(true) = self.try_eat(|t| t == &Token::RParen) {
                break;
            } else {
                self.consume_if(|t| t == &Token::Comma, self.error("expected comma between parameter names"))?;
            }
        }
        // self.consume_if(|t| t == &Token::RParen, self.error("expected right paren after parameter list"))?;
        Ok(param_vec)
    }
    /// parses "{" expr "}" syntax. Assumes opening '{' consumed in nud
    fn parse_block_expr(&mut self) -> anyhow::Result<Expr> {
        Ok(Expr::Block(self.parse_block_items()?))
    }

    fn parse_block_items(&mut self) -> anyhow::Result<Box<[Expr]>> {
        // unit
        if let Some(true) = self.try_eat(|t| t == &Token::RBrace) {
            return Ok(Vec::new().into());
        }
        let mut expressions = Vec::new();
        loop {
            let e = self.expr(Token::LBrace.np())?;
            expressions.push(e);
            if let Some(true) = self.try_eat(|t| t == &Token::Semicolon) {
                if matches!(self.peek(), Some(Token::RBrace)) {
                    break;
                }
            } else {
                break;
            }
        }
        self.consume_if(|t| t == &Token::RBrace, self.error("expected closing '}'"))?;
        Ok(expressions.into())
    }

    fn intern(&mut self, start: usize, end: usize) -> anyhow::Result<ConstantId> {
        let s = self.tokens.slice_source(start, end).context("parser intern string")?;
        Ok(self.constant_tbl.intern(s.into()))
    }
}
