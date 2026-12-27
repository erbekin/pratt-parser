use std::{fmt::Display, rc::Rc};

use crate::{constbl::ConstantId, value::Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Eq,
    Neq,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Display for BinOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Eq => "==",
            BinOp::Neq => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

impl Display for UnaryOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            UnaryOp::Neg => "-",
            UnaryOp::Not => "!",
        };
        write!(f, "{}", s)
    }
}

#[derive(Clone)]
pub enum Expr {
    Binary(Box<Expr>, Box<Expr>, BinOp),
    Unary(Box<Expr>, UnaryOp),
    DefVar(DefVarState),
    GetVar(ConstantId),
    SetVar(ConstantId, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    While {
        cond: Box<Expr>,
        using: Option<Box<[Expr]>>,
        body: Box<Expr>,
    },
    DefFunc(DefFuncState),
    Grouping(Box<Expr>),
    Call(Box<Expr>, Box<[Expr]>),
    Block(Box<[Expr]>),
    Literal(Value),
}

#[derive(Clone)]
pub enum DefVarState {
    Uninit(ConstantId),
    Init(ConstantId, Box<Expr>),
}
impl Display for DefVarState{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefVarState::Uninit(ident) => write!(f, "let {}", ident),
            DefVarState::Init(ident, expr) => write!(f, "let {} = ({})", ident, expr),
        }
    }
}
#[derive(Clone)]
pub enum DefFuncState {
    // func name and param names as header
    Unbodied(ConstantId, Vec<ConstantId>),
    // header and body
    Bodied(ConstantId, Vec<ConstantId>, Rc<Expr>),
}

impl Display for DefFuncState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefFuncState::Unbodied(name, items) => write!(f, "deffunc({}){:?}", name, items),
            DefFuncState::Bodied(name, items, expr) => write!(f, "deffunc({}){:?}=({})", name, items, expr),
        }
    }
}
impl Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expr::Binary(expr, expr1, token) => write!(f, "({} {} {})", expr, token, expr1),
            Expr::Grouping(expr) => write!(f, "({})", expr),
            Expr::Literal(a) => write!(f, "{}", a),
            Expr::GetVar(token) => write!(f, "{}", token),
            Expr::SetVar(token, expr) => write!(f, "({} = {})", token, expr),
            Expr::Unary(expr, token) => write!(f, "({} {})", token, expr),
            Expr::DefVar(name) => write!(f, "({})", name),
            Expr::DefFunc(def_func_state) => write!(f, "({})", def_func_state),
            Expr::Call(expr, exprs) => {
                write!(f, "call({})[", expr)?;
                for e in exprs {
                    write!(f, "({}), ", e)?;
                }
                write!(f, "]")?;
                Ok(())
            },
            Expr::Block(exprs) => {
                write!(f, "[")?;
                for e in exprs.iter() {
                    write!(f, "({})", e)?;
                }
                write!(f, "]")?;
                Ok(())
            },
            Expr::If(expr, expr1, expr2) => write!(f, "if({})({})-else({})", expr, expr1, expr2),
            Expr::While { cond, using, body } => match using {
                Some(init_exprs) => {
                    write!(f, "while({})-using[", cond)?;
                    for e in init_exprs.iter() {
                        write!(f, "({})", e)?;
                    }
                    write!(f, "]-do({})", body)
                }
                None => write!(f, "while({})-do({})", cond, body),
            },
        }
    }
}
