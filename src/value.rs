use std::{cell::RefCell, fmt::Display, rc::Rc};

use crate::{expr::Expr, native::NativeFunction, runtime::env::Environment};

#[derive(Clone)]
pub enum Value {
    // i64 number value. This is different from Token::Number
    Int(i64),
    Float(f64),
    // Bool value represents true or false.
    Bool(bool),
    Function(Rc<FunctionDef>),
    NativeFunction(Rc<RefCell<dyn NativeFunction>>),
    Unit,
}



// A helper struct to hold the function data
#[derive(Clone)]
pub struct FunctionDef {
    pub name: Rc<str>,
    pub params: Rc<[Rc<str>]>,
    pub body: Rc<Expr>,
    pub env: Rc<RefCell<Environment>>
}
impl Display for FunctionDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "function<{}{:?}>", self.name, self.params)
    }
}

impl Value {
    pub fn meta_type(&self) -> &'static str {
        match self {
            Value::Int(_) => "<number>",
            Value::Float(_) => "<float>",
            Value::Bool(_) => "<bool>",
            Value::Unit => "<unit>",
            Value::Function(_) => "<function>",
            Value::NativeFunction(_) => "<native_fn>",
        }
    }
}
impl Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Unit => write!(f, "()"),
            Value::Function(fun) => write!(f, "{}", fun.as_ref()),
            Value::NativeFunction(ref_cell) => write!(f, "native_fn<{}>", ref_cell.borrow().name()),
            Value::Float(n) => write!(f, "{}", n),
        }
    }
}
