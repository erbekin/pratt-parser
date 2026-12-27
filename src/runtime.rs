use std::borrow::Cow;
use std::io::{self, Write};
use std::{cell::RefCell, rc::Rc};

use anyhow::{anyhow, bail};

use crate::constbl::ConstantId;
use crate::constbl::ConstantTable;
use crate::native::NativeFunction;
use crate::value::FunctionDef;
use crate::value::Value;
use crate::{
    expr::{DefFuncState, DefVarState, Expr},
    runtime::env::Environment,
    token::Token,
};

pub struct Runtime {
    current_env: Rc<RefCell<Environment>>,
    constants: ConstantTable,
}
impl Runtime {
    fn new() -> Self {
        Self {
            current_env: Rc::new(RefCell::new(Environment::new())),
            constants: ConstantTable::new(),
        }
    }
    pub fn get_constant_table_mut(&mut self) -> &mut ConstantTable {
        &mut self.constants
    }
    pub fn eval(&mut self, expr: Expr) -> anyhow::Result<Value> {
        let res = self.eval_expr(&expr);
        res
    }

    /// Display some value in context of runtime.
    /// For now, this is used for string display
    /// other value types is displayed trivially
    pub fn display_value<W: Write>(&self, writer: &mut W, value: &Value) -> io::Result<()> {
        match value {
            Value::String(s) => {
                let str = self.get_constant(*s).ok_or(io::Error::other("display_value: intern string was not found"))?;
                write!(writer, "\"{}\"", str)?;
            }
            other => {
                write!(writer, "{}", other)?;
            }
        }
        Ok(())
    }

    fn get_constant(&self, id: ConstantId) -> Option<Rc<str>> {
        self.constants.get(id)
    }
    fn eval_expr(&mut self, expr: &Expr) -> anyhow::Result<Value> {
        match expr {
            Expr::Binary(a, b, op_token) => {
                let left = self.eval_expr(a)?;
                let right = self.eval_expr(b)?;
                let result = match op_token {
                    Token::Star => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a * b),
                        (l, r) => bail!("Cannot multiply {} with {}", l.meta_type(), r.meta_type()),
                    },
                    Token::Plus => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a + b),
                        (l, r) => bail!("Cannot add {} to {}", l.meta_type(), r.meta_type()),
                    },
                    Token::Minus => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a - b),
                        (l, r) => {
                            bail!("Cannot substract {} from {}", r.meta_type(), l.meta_type())
                        }
                    },
                    Token::EqualEqual => match (left, right) {
                        (Value::Bool(a), Value::Bool(b)) => Value::Bool(a == b),
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a == b),
                        (Value::String(a), Value::String(b)) => Value::Bool(a == b),
                        (l, r) => bail!(
                            "Cannot perform equality check between {} and {}",
                            l.meta_type(),
                            r.meta_type()
                        ),
                    },
                    Token::LessThan => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a < b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '<'",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    Token::GreaterThan => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a > b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '>'",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    Token::LessEqual => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a <= b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '<='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    Token::GreaterEqual => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a >= b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '>='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    Token::BangEqual => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a != b),
                        (Value::Bool(a), Value::Bool(b)) => Value::Bool(a != b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '!='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    t => {
                        bail!("invalid binary op: {}", t)
                    }
                };
                Ok(result)
            }
            Expr::DefVar(var_state) => {
                match var_state {
                    DefVarState::Uninit(var) => bail!("missing initializer at let {}", var),
                    DefVarState::Init(var_id, expr) => {
                        let val = self.eval_expr(expr)?;
                        self.current_env
                            .borrow_mut()
                            .def_var(self.get_constant(*var_id).expect("intern"), val);
                    }
                }
                Ok(Value::Unit)
            }
            Expr::GetVar(var_id) => {
                let s = &self.get_constant(*var_id).expect("intern");
                self.current_env
                    .borrow()
                    .get_var(s)
                    .ok_or(anyhow!("undefined variable '{}'", s))
            }
            Expr::SetVar(var_id, expr) => {
                let val = self.eval_expr(expr)?;
                let var = self.get_constant(*var_id).expect("intern");
                self.current_env
                    .borrow_mut()
                    .set_var(var, val.clone())
                    .map_err(|e| anyhow!("{}", e))?;
                Ok(val)
            }
            Expr::DefFunc(def_func_state) => match def_func_state {
                DefFuncState::Unbodied(name, _) => {
                    bail!("missing body of function {}", name);
                }

                DefFuncState::Bodied(name, items, expr) => {
                    let captured_env = Rc::clone(&self.current_env);
                    let name_str = self.get_constant(*name).expect("intern");
                    let params: Rc<_> = items
                        .into_iter()
                        .map(|id| self.get_constant(*id).expect("intern"))
                        .collect();
                    let func_def = FunctionDef {
                        name: name_str.clone(),
                        params: params,
                        body: expr.clone(),
                        env: captured_env,
                    };
                    self.current_env
                        .borrow_mut()
                        .def_var(name_str, Value::Function(Rc::new(func_def)));
                    Ok(Value::Unit)
                }
            },
            Expr::Grouping(a) => self.eval_expr(a),
            Expr::Call(func_expr, args) => {
                let callee = self.eval_expr(func_expr)?;
                match callee {
                    Value::Function(func_def) => self.call_func(func_def, args),
                    Value::NativeFunction(native_fn) => {
                        self.call_native_func(native_fn.clone(), args)
                    }
                    other => {
                        bail!("cannot call type {}", other.meta_type())
                    }
                }
            }
            Expr::Literal(a) => Ok(a.clone()),
            Expr::Unary(expr, token) => {
                let v = self.eval_expr(expr)?;
                match token {
                    Token::Minus => match v {
                        Value::Int(n) => Ok(Value::Int(-n)),
                        other => Err(anyhow!("cannot negate a {}", other.meta_type())),
                    },
                    Token::Bang => match v {
                        Value::Bool(b) => Ok(Value::Bool(!b)),
                        other => Err(anyhow!("cannot logic complement {}", other.meta_type())),
                    },
                    _ => {
                        bail!("invalid unary operator")
                    }
                }
            }

            // 2.02:17237 Bug Fixed by Gemini: '?' operator causes to stay in fail state
            Expr::Block(exprs) => {
                // 1. Setup Scope
                let outer = Rc::clone(&self.current_env);
                let inner = Rc::new(RefCell::new(Environment::new_inner(outer.clone())));
                self.current_env = inner;

                // 2. Wrap execution in a closure to catch control flow
                let result = (|| {
                    let mut last_val = Value::Unit;
                    for e in exprs {
                        last_val = self.eval_expr(e)?;
                    }
                    Ok(last_val)
                })(); // <--- Immediately call it

                // 3. Restore Scope (Runs whether 'result' is Ok or Err)
                self.current_env = outer;

                // 4. Return result
                result
            }
            Expr::If(condition, if_body, else_body) => {
                let cond_val = self.eval_expr(condition)?;
                let is_true = match cond_val {
                    Value::Bool(b) => b,
                    other => {
                        bail!(
                            "in if expression: expected a boolean value but found: {}",
                            other.meta_type()
                        )
                    }
                };
                if is_true {
                    self.eval_expr(if_body)
                } else {
                    self.eval_expr(else_body)
                }
            }
        }
    }

    fn call_func(&mut self, func_def: Rc<FunctionDef>, args: &[Expr]) -> anyhow::Result<Value> {
        if func_def.params.len() != args.len() {
            bail!(
                "while calling function {}: wrong arg count: expected {} arguments found {}",
                func_def.name,
                func_def.params.len(),
                args.len()
            )
        }

        // 1. Evaluate arguments in the CALLER'S scope (Correct!)
        let args: Vec<_> = {
            args.into_iter()
                .map(|e| self.eval_expr(e))
                .collect::<anyhow::Result<_>>()?
        };

        // 2. Prepare the environments
        let FunctionDef {
            params,
            body,
            env: closure_env, // The captured environment "birthplace"
            ..
        } = func_def.as_ref().clone();

        // Save the CALLER'S environment so we can go back home later
        let caller_env = Rc::clone(&self.current_env);

        // create local scope child of the CLOSURE'S env (Lexical Scoping)
        let local_env = Rc::new(RefCell::new(Environment::new_inner(Rc::clone(
            &closure_env,
        ))));

        // 3. Fill arguments
        {
            let mut env_mut = local_env.borrow_mut();
            for (param, value) in params.into_iter().zip(args.into_iter()) {
                env_mut.def_var(param.clone(), value);
            }
        }

        // 4. Switch and Execute (Protected)
        self.current_env = local_env;

        let result = (|| self.eval_expr(&body))();

        // 5. Restore the CALLER'S environment (Runs even if body failed)
        self.current_env = caller_env;

        result
    }
    fn call_native_func(
        &mut self,
        native_fn: Rc<RefCell<dyn NativeFunction>>,
        args: &[Expr],
    ) -> anyhow::Result<Value> {
        {
            let borrow = native_fn.borrow();
            if borrow.arity() != args.len() {
                bail!(
                    "in native function '{}': expected {} arguments got {}",
                    borrow.name(),
                    borrow.arity(),
                    args.len()
                );
            }
        }
        let args: Vec<_> = {
            args.into_iter()
                .map(|e| self.eval_expr(e))
                .collect::<anyhow::Result<_>>()?
        };
        let mut borrow_mut = native_fn.borrow_mut();
        borrow_mut.call(&args)
    }
    pub fn debug_env(&self) {
        self.current_env.borrow().debug_print();
    }
    pub fn debug_constant_table(&self) {
        self.constants.debug_print();
    }
}

pub(crate) mod env {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use crate::value::Value;

    pub struct Environment {
        outer: Option<Rc<RefCell<Environment>>>,
        var_map: HashMap<Rc<str>, Value>,
    }

    #[derive(Debug, thiserror::Error)]
    pub enum SetVarError {
        #[error("undefined variable: {0}")]
        UndefinedVariable(Rc<str>),
        #[error("mismatched types: expected value with type {0}, found type {1}")]
        MismatchedTypes(&'static str, &'static str),
    }

    impl Environment {
        pub fn new() -> Self {
            Self {
                outer: None,
                var_map: HashMap::new(),
            }
        }

        pub fn new_inner(outer: Rc<RefCell<Environment>>) -> Self {
            Self {
                outer: Some(outer),
                var_map: HashMap::new(),
            }
        }

        // returns true if this var was not override any
        pub fn def_var(&mut self, var: Rc<str>, val: Value) -> bool {
            self.var_map.insert(var, val).is_none()
        }
        pub fn get_var(&self, var: &str) -> Option<Value> {
            match self.var_map.get(var) {
                Some(val) => return Some(val.clone()),
                None => {}
            };
            if let Some(outer_env) = &self.outer {
                let outer_env = outer_env.borrow();
                outer_env.get_var(var)
            } else {
                None
            }
        }
        pub fn set_var(&mut self, var: Rc<str>, val: Value) -> Result<(), SetVarError> {
            match self.var_map.get_mut(&var) {
                Some(old_val) => {
                    match (old_val, val) {
                        (Value::Bool(old), Value::Bool(new)) => *old = new,
                        (Value::Int(old), Value::Int(new)) => *old = new,
                        (Value::String(old), Value::String(new)) => *old = new,
                        (Value::Function(old), Value::Function(new)) => *old = new,
                        (Value::Float(old), Value::Float(new)) => *old = new,
                        (Value::Unit, Value::Unit) => {}
                        (old, new) => {
                            return Err(SetVarError::MismatchedTypes(
                                old.meta_type(),
                                new.meta_type(),
                            ));
                        }
                    }
                    Ok(())
                }
                None => {
                    if let Some(outer) = &mut self.outer {
                        let mut outer = outer.borrow_mut();
                        outer.set_var(var, val)
                    } else {
                        Err(SetVarError::UndefinedVariable(var))
                    }
                }
            }
        }
        pub fn debug_print(&self) {
            for (var, val) in self.var_map.iter() {
                println!("{} = {}", var, val);
            }
            if let Some(outer) = &self.outer {
                outer.borrow().debug_print();
            }
        }
    }
}

pub struct RuntimeBuilder {
    native_functions: Vec<Rc<RefCell<dyn NativeFunction>>>,
    rt : Runtime,
}
impl RuntimeBuilder {
    pub fn new() -> Self {
        Self {
            native_functions: Vec::new(),
            rt : Runtime::new(),
        }
    }
    pub fn define_native<T: NativeFunction + 'static>(&mut self, native_fn: T){
        self.native_functions.push(Rc::new(RefCell::new(native_fn)));
    }
    pub fn add_intern_string(&mut self, s : String) -> ConstantId {
        self.rt.constants.intern(Cow::Owned(s))
    }
    pub fn build(mut self) -> Runtime {
        let mut borrow = self.rt.current_env.borrow_mut();
        for native in self.native_functions {
            let var = {
                let nat_borrow = native.borrow();
                let name = nat_borrow.name();
                let id = self.rt.constants.intern(name.into());
                self.rt.constants.get(id).expect("this was intern string")
            };
            borrow.def_var(var, Value::NativeFunction(native));
        }
        drop(borrow);
        self.rt
    }
}
