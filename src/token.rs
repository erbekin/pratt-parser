use std::{fmt::Display, ops::AddAssign, rc::Rc};

use anyhow::{Context, bail};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Token {
    Bang,
    BangEqual,
    Comma,
    Echo,
    Else,
    Eof,
    Equal,
    EqualEqual,
    False,
    FloatLiteral(f64),
    GreaterEqual,
    GreaterThan,
    Ident { start: usize, end: usize },
    If,
    IntLiteral(i64),
    Let,
    LessEqual,
    LessThan,
    LBrace,
    LParen,
    Minus,
    Plus,
    RBrace,
    RParen,
    Semicolon,
    Star,
    True,
}
impl Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::IntLiteral(a) => write!(f, "number({})", a),
            Token::Ident { start, end } => write!(f, "ident({}, {})", start, end),
            Token::Equal => write!(f, "="),
            Token::EqualEqual => write!(f, "=="),
            Token::Star => write!(f, "*"),
            Token::Plus => write!(f, "+"),
            Token::Eof => write!(f, "EOF"),
            Token::LParen => write!(f, "("),
            Token::LessThan => write!(f, "<"),
            Token::RParen => write!(f, ")"),
            Token::Minus => write!(f, "-"),
            Token::True => write!(f, "true"),
            Token::False => write!(f, "false"),
            Token::Bang => write!(f, "!"),
            Token::GreaterThan => write!(f, ">"),
            Token::GreaterEqual => write!(f, ">="),
            Token::LessEqual => write!(f, "<="),
            Token::BangEqual => write!(f, "!="),
            Token::Let => write!(f, "let"),
            Token::Echo => write!(f, "echo"),
            Token::Comma => write!(f, ","),
            Token::LBrace => write!(f, "{{"),
            Token::RBrace => write!(f, "}}"),
            Token::Semicolon => write!(f, ";"),
            Token::Else => write!(f, "else"),
            Token::If => write!(f, "if"),
            Token::FloatLiteral(n) => write!(f, "float({})", n),
        }
    }
}

impl Token {
    pub const fn lp(&self) -> isize {
        match self {
            Token::Bang => -990,
            Token::BangEqual => 20,
            Token::Comma => -992,
            Token::Echo => -992,
            Token::Else => -990,
            Token::Eof => -1000,
            Token::Equal => 2,
            Token::EqualEqual => 20,
            Token::False => 0,
            Self::GreaterEqual => 25,
            Token::GreaterThan => 25,
            Token::Ident { start: _, end: _ } => 0,
            Token::If => -990,
            Token::Let => -991,
            Token::LBrace => -990,
            Token::LParen => 70,
            Self::LessEqual => 25,
            Token::LessThan => 25,
            Token::Minus => 30,
            Token::IntLiteral(_) => 0,
            Token::Plus => 30,
            Token::RBrace => -990,
            Token::RParen => -100,
            Token::Semicolon => -10,
            Token::Star => 40,
            Token::True => 0,
            Token::FloatLiteral(_) => 0,
        }
    }
    pub const fn rp(&self) -> isize {
        match self {
            // equal is right associative
            Token::Equal => 10,
            Token::LParen => 0,
            Token::If => 0,
            other => other.lp(),
        }
    }
    pub const fn np(&self) -> isize {
        match self {
            Token::Minus => 40,
            Token::Echo => 0,
            Token::Bang => 40,
            Token::Let => 0,
            Token::LParen => -990,
            Token::LBrace => 0,
            Token::If => 0,
            other => other.lp(),
        }
    }
}

pub struct Tokenizer {
    token_buf: Vec<Token>,
    ip: usize, // input pointer
    input: Vec<u8>,
}

impl Tokenizer {
    pub fn new(input: String) -> Self {
        let buf = input.into_bytes();
        Self {
            token_buf: Vec::new(),
            ip: 0,
            input: buf,
        }
    }
    pub fn tokenize(mut self) -> anyhow::Result<Tokens> {
        while let Some(t) = self.next() {
            match t {
                t if t.is_ascii_whitespace() => {
                    continue;
                }
                t if t.is_ascii_alphabetic() => {
                    let ident = self.identifier(self.ip - 1);
                    self.token_buf.push(ident);
                }
                t if t.is_ascii_digit() => {
                    let start = self.ip - 1;
                    let mut end = start;
                    while let Some(d) = self.look_ahead(0)
                        && d.is_ascii_digit()
                    {
                        end += 1;
                        self.next();
                    }
                    let tok = match (self.look_ahead(0), self.look_ahead(1)) {
                        (Some(d1), Some(d2)) if d1 == b'.' && (d2.is_ascii_digit() || d2.is_ascii_whitespace()) => {
                            self.next();
                            end += 1;
                            while let Some(d) = self.look_ahead(0)
                                && d.is_ascii_digit()
                            {
                                end += 1;
                                self.next();
                            }
                            let slice = &self.input[start..=end];
                            let s = str::from_utf8(slice)?;
                            println!("parsing: {}", s);
                            Token::FloatLiteral(s.parse().context("TokenError: couldn't parse float literal")?)
                        }
                        (Some(d1), None) if d1 == b'.' => {
                            self.next();
                            end += 1;
                            let slice = &self.input[start..=end];
                            let s = str::from_utf8(slice)?;
                            println!("parsing: {}", s);
                            Token::FloatLiteral(s.parse().context("TokenError: couldn't parse float literal")?)
                        }
                        (None, None) | (Some(_), Some(_))=> {
                            let slice = &self.input[start..=end];
                            let s = str::from_utf8(slice)?;
                            Token::IntLiteral(s.parse().context("TokenError: couldn't parse integer literal")?)
                        }
                        (_, _) => unreachable!("lookahead 0 cannot be None when lookahead 1 is Some")
                    };

                    self.token_buf.push(tok);
                }
                b'*' => self.token_buf.push(Token::Star),

                b'+' => self.token_buf.push(Token::Plus),

                b'(' => self.token_buf.push(Token::LParen),

                b')' => self.token_buf.push(Token::RParen),

                b'=' => {
                    // first check for Token::EqualEqual
                    if let Some(true) = self.try_eat(b'=') {
                        self.token_buf.push(Token::EqualEqual);
                    } else {
                        self.token_buf.push(Token::Equal);
                    }
                }

                b'-' => self.token_buf.push(Token::Minus),
                b',' => self.token_buf.push(Token::Comma),
                b'{' => self.token_buf.push(Token::LBrace),
                b'}' => self.token_buf.push(Token::RBrace),
                b';' => self.token_buf.push(Token::Semicolon),
                b'<' => {
                    if let Some(true) = self.try_eat(b'=') {
                        self.token_buf.push(Token::LessEqual);
                    } else {
                        self.token_buf.push(Token::LessThan);
                    }
                }
                b'>' => {
                    if let Some(true) = self.try_eat(b'=') {
                        self.token_buf.push(Token::GreaterEqual);
                    } else {
                        self.token_buf.push(Token::GreaterThan);
                    }
                }
                b'!' => {
                    if let Some(true) = self.try_eat(b'=') {
                        self.token_buf.push(Token::BangEqual);
                    } else {
                        self.token_buf.push(Token::Bang);
                    }
                }
                t => {
                    bail!(
                        "TokenError: unrecognized character in the input stream : {}",
                        char::from(t)
                    )
                }
            }
        }
        self.token_buf.push(Token::Eof);
        Ok(Tokens::new(self.token_buf, self.input))
    }
    fn identifier(&mut self, start: usize) -> Token {
        let mut end = start;
        while let Some(s) = self.look_ahead(0)
            && (s.is_ascii_alphanumeric() || s == b'_')
        {
            self.next();
            end += 1;
        }
        match &self.input[start..=end] {
            b"echo" => Token::Echo,
            b"let" => Token::Let,
            b"true" => Token::True,
            b"false" => Token::False,
            b"if" => Token::If,
            b"else" => Token::Else,
            _ => Token::Ident { start, end }
        }
    }
    fn next(&mut self) -> Option<u8> {
        match self.input.get(self.ip) {
            Some(byte) => {
                self.ip.add_assign(1); // increment tp
                Some(*byte)
            }
            None => None,
        }
    }
    fn look_ahead(&self, n: usize) -> Option<u8> {
        self.input.get(self.ip + n).copied()
    }
    /// tries to eat next token if it is `t`.
    /// None indicates there is no next token.
    /// Some(false) indicates next token is not `t`
    /// Some(true) indicates next token is `t`.
    /// If next token is `t` this will consume it.
    /// Otherwise, does nothing.
    fn try_eat(&mut self, t: u8) -> Option<bool> {
        if self.look_ahead(0)? == t {
            self.next(); // eat
            Some(true)
        } else {
            Some(false) // do nothing
        }
    }
    // fn is_eof(&self) -> bool {
    //     self.input.is_empty()
    // }
}

pub struct Tokens {
    tokens: Vec<Token>,
    tp: usize, // token pointer
    source_bytes: Rc<[u8]>,
}

#[derive(Debug, thiserror::Error)]
pub enum SourceSliceErr {
    #[error("range is out of bounds: [{0}..={1}]")]
    OutOfBounds(usize, usize),
    #[error("invalid utf8: {0}")]
    Utf8Error(#[from] core::str::Utf8Error)
}

impl Tokens {
    fn new(tokens: Vec<Token>, source: Vec<u8>) -> Self {
        Self {
            tokens,
            tp: 0,
            source_bytes: Rc::from(source),
        }
    }
    pub fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.tp).copied();
        self.tp.add_assign(1);
        t
    }
    pub fn lookahead(&self, n: usize) -> Option<&Token> {
        self.tokens.get(self.tp + n)
    }
    pub fn slice_source(&self, start: usize, end: usize) -> Result<&str, SourceSliceErr> {
        let slice = self.source_bytes.get(start..=end).ok_or(SourceSliceErr::OutOfBounds(start, end))?;
        let s = str::from_utf8(slice)?;
        Ok(s)
    }
}
