use std::{cell::RefCell, fmt::Display, rc::Rc};

use crate::{constbl::ConstantId, expr::Expr, native::NativeFunction, runtime::env::Environment};

#[derive(Clone)]
pub enum Value {
    // i64 number value. This is different from Token::Number
    Int(i64),
    Float(f64),
    // Bool value represents true or false.
    Bool(bool),
    String(ConstantId),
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

pub mod consts {
    pub const VALUE_META_TYPE_INT : &str = "<number>";
    pub const VALUE_META_TYPE_FLOAT : &str = "<float>";
    pub const VALUE_META_TYPE_BOOL : &str = "<bool>";
    pub const VALUE_META_TYPE_STRING : &str = "<str>";
    pub const VALUE_META_TYPE_UNIT : &str = "<unit>";
    pub const VALUE_META_TYPE_FUNCTION : &str = "<function>";
    pub const VALUE_META_TYPE_NATIVE_FUNCTION : &str = "<native_fn>";
}



impl Value {
    pub fn meta_type(&self) -> &'static str {
        use consts::*;
        match self {
            Value::Int(_) => VALUE_META_TYPE_INT,
            Value::Float(_) => VALUE_META_TYPE_FLOAT,
            Value::Bool(_) => VALUE_META_TYPE_BOOL,
            Value::String(_) => VALUE_META_TYPE_STRING,
            Value::Unit => VALUE_META_TYPE_UNIT,
            Value::Function(_) => VALUE_META_TYPE_FUNCTION,
            Value::NativeFunction(_) => VALUE_META_TYPE_NATIVE_FUNCTION,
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
            Value::String(s) => write!(f, "str<{}>", s),
        }
    }
}
