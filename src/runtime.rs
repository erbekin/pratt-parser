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
    expr::{BinOp, DefFuncState, DefVarState, Expr, UnaryOp},
    runtime::env::Environment,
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
            Expr::Binary(a, b, op) => {
                let left = self.eval_expr(a)?;
                let right = self.eval_expr(b)?;
                let result = match op {
                    BinOp::Mul => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a * b),
                        (l, r) => bail!("Cannot multiply {} with {}", l.meta_type(), r.meta_type()),
                    },
                    BinOp::Add => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a + b),
                        (l, r) => bail!("Cannot add {} to {}", l.meta_type(), r.meta_type()),
                    },
                    BinOp::Sub => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Int(a - b),
                        (l, r) => {
                            bail!("Cannot substract {} from {}", r.meta_type(), l.meta_type())
                        }
                    },
                    BinOp::Eq => match (left, right) {
                        (Value::Bool(a), Value::Bool(b)) => Value::Bool(a == b),
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a == b),
                        (Value::String(a), Value::String(b)) => Value::Bool(a == b),
                        (l, r) => bail!(
                            "Cannot perform equality check between {} and {}",
                            l.meta_type(),
                            r.meta_type()
                        ),
                    },
                    BinOp::Lt => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a < b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '<'",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    BinOp::Gt => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a > b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '>'",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    BinOp::Le => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a <= b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '<='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    BinOp::Ge => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a >= b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '>='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
                    BinOp::Neq => match (left, right) {
                        (Value::Int(a), Value::Int(b)) => Value::Bool(a != b),
                        (Value::Bool(a), Value::Bool(b)) => Value::Bool(a != b),
                        (l, r) => bail!(
                            "Cannot compare type {} with type {} using operator '!='",
                            r.meta_type(),
                            l.meta_type()
                        ),
                    },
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
            Expr::Unary(expr, op) => {
                let v = self.eval_expr(expr)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(n) => Ok(Value::Int(-n)),
                        other => Err(anyhow!("cannot negate a {}", other.meta_type())),
                    },
                    UnaryOp::Not => match v {
                        Value::Bool(b) => Ok(Value::Bool(!b)),
                        other => Err(anyhow!("cannot logic complement {}", other.meta_type())),
                    },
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
            Expr::While { cond, using, body } => {
                let outer = Rc::clone(&self.current_env);
                let loop_env = Rc::new(RefCell::new(Environment::new_inner(outer.clone())));
                self.current_env = loop_env;

                let result = (|| {
                    let mut last_val = Value::Unit;
                    if let Some(init_exprs) = using {
                        for e in init_exprs.iter() {
                            last_val = self.eval_expr(e)?;
                        }
                    }

                    loop {
                        let cond_val = self.eval_expr(cond)?;
                        let is_true = match cond_val {
                            Value::Bool(b) => b,
                            other => {
                                bail!(
                                    "in while expression: expected a boolean value but found: {}",
                                    other.meta_type()
                                )
                            }
                        };
                        if !is_true {
                            break;
                        }
                        last_val = self.eval_expr(body)?;
                    }
                    Ok(last_val)
                })();

                self.current_env = outer;
                result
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
        borrow_mut.call(&args, &self.constants)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parser::Parser, token::Tokenizer};

    fn eval_str(rt: &mut Runtime, src: &str) -> anyhow::Result<Value> {
        let tokens = Tokenizer::new(src.to_owned()).tokenize()?;
        let expr = Parser::new(tokens, rt.get_constant_table_mut()).parse()?;
        rt.eval(expr)
    }

    #[test]
    fn while_with_using_scopes_var() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(&mut rt, "let r = while t < 5 using { let t = 0 } do { t = t + 1 }; r");
        // In this language, single top-level expressions are parsed, so run in a block
        assert!(val.is_err());

        let val = eval_str(
            &mut rt,
            "{ let r = while t < 5 using { let t = 0 } do { t = t + 1 }; r }",
        )
        .unwrap();
        assert!(matches!(val, Value::Int(5)));

        let outer_t = eval_str(&mut rt, "t");
        assert!(outer_t.is_err());
    }

    #[test]
    fn while_without_using_mutates_outer() {
        let mut rt = RuntimeBuilder::new().build();
        eval_str(&mut rt, "let t = 0").unwrap();
        let val = eval_str(&mut rt, "while t < 3 do { t = t + 1 }").unwrap();
        assert!(matches!(val, Value::Int(3)));
        let t_val = eval_str(&mut rt, "t").unwrap();
        assert!(matches!(t_val, Value::Int(3)));
    }

    #[test]
    fn while_block_cond_and_used_as_expression() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(
            &mut rt,
            "(while { let step = 1; t < 3 } using { let t = 0; let sum = 0 } do { t = t + 1; sum = sum + t; sum }) + 10",
        )
        .unwrap();
        assert!(matches!(val, Value::Int(16)));
    }

    #[test]
    fn while_zero_iterations_returns_unit() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(&mut rt, "while false do { 42 }").unwrap();
        assert!(matches!(val, Value::Unit));
    }

    #[test]
    fn while_zero_iterations_returns_using_value() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(&mut rt, "while false using { let t = 10; t } do { t = t + 1; t }").unwrap();
        assert!(matches!(val, Value::Int(10)));

        let unit_val = eval_str(&mut rt, "while false using { let t = 10 } do { 42 }").unwrap();
        assert!(matches!(unit_val, Value::Unit));
    }

    #[test]
    fn while_last_write_wins_across_types() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(
            &mut rt,
            "while t < 2 using { let t = 0 } do { t = t + 1; if t == 1 { 10 } else { \"done\" } }",
        )
        .unwrap();
        match val {
            Value::String(cid) => assert_eq!(rt.get_constant(cid).as_deref(), Some("done")),
            other => panic!("expected string, got {}", other.meta_type()),
        }
    }

    #[test]
    fn while_non_bool_cond_errors_and_restores_env() {
        let mut rt = RuntimeBuilder::new().build();
        eval_str(&mut rt, "let sentinel = 99").unwrap();
        let err = eval_str(&mut rt, "while 1 using { let sentinel = 0 } do { 2 }");
        assert!(err.is_err());
        let after = eval_str(&mut rt, "sentinel").unwrap();
        assert!(matches!(after, Value::Int(99)));
    }

    #[test]
    fn int_literal_before_eof_single_char() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(&mut rt, "(25)").unwrap();
        assert!(matches!(val, Value::Int(25)));
    }

    #[test]
    fn equal_is_right_associative() {
        let mut rt = RuntimeBuilder::new().build();
        let val = eval_str(&mut rt, "{ let a = 0; let b = 0; a = b = 5 }").unwrap();
        assert!(matches!(val, Value::Int(5)));

        let both = eval_str(&mut rt, "{ let a = 0; let b = 0; a = b = 5; a + b }").unwrap();
        assert!(matches!(both, Value::Int(10)));

        let let_chain = eval_str(&mut rt, "{ let a = 0; let x = a = 7; x + a }").unwrap();
        assert!(matches!(let_chain, Value::Int(14)));
    }

    #[test]
    fn clock_returns_positive_monotonic_float() {
        let mut builder = RuntimeBuilder::new();
        crate::native::core_functions::define_all(&mut builder);
        let mut rt = builder.build();

        let t1 = match eval_str(&mut rt, "clock()").unwrap() {
            Value::Float(f) => f,
            other => panic!("expected float, got {}", other.meta_type()),
        };
        let t2 = match eval_str(&mut rt, "clock()").unwrap() {
            Value::Float(f) => f,
            other => panic!("expected float, got {}", other.meta_type()),
        };
        assert!(t1 > 0.0);
        assert!(t2 >= t1);
    }

    #[test]
    fn print_returns_unit_and_checks_arity() {
        let mut builder = RuntimeBuilder::new();
        crate::native::core_functions::define_all(&mut builder);
        let mut rt = builder.build();

        assert!(matches!(eval_str(&mut rt, "print(\"Hello World\")").unwrap(), Value::Unit));
        assert!(matches!(eval_str(&mut rt, "print(42)").unwrap(), Value::Unit));
        assert!(eval_str(&mut rt, "print()").is_err());
    }

    #[test]
    #[ignore]
    fn benchmark_interpreter() {
        let mut builder = RuntimeBuilder::new();
        crate::native::core_functions::define_all(&mut builder);
        let mut rt = builder.build();

        fn now_clock(rt: &mut Runtime) -> f64 {
            match eval_str(rt, "clock()").unwrap() {
                Value::Float(f) => f,
                other => panic!("expected float, got {}", other.meta_type()),
            }
        }

        fn run_bench(rt: &mut Runtime, label: &str, expr_src: &str) {
            let t0 = now_clock(rt);
            let res = eval_str(rt, expr_src).unwrap();
            let t1 = now_clock(rt);
            let ms = (t1 - t0) * 1000.0;
            println!("{label:<32} => {res:<24} ({ms:.3} ms)");
        }

        // 1. Recursive Fibonacci
        eval_str(
            &mut rt,
            "let rfib(n) = if n < 2 { n } else { rfib(n - 1) + rfib(n - 2) }",
        )
        .unwrap();
        run_bench(&mut rt, "rfib(25)", "rfib(25)");
        run_bench(&mut rt, "rfib(28)", "rfib(28)");

        // 2. Iterative while-loop sum
        run_bench(
            &mut rt,
            "while sum(1..=100000)",
            "while i < 100000 using { let i = 0; let s = 0; s } do { i = i + 1; s = s + i; s }",
        );

        // 3. Iterative Fibonacci repeated 1000x
        eval_str(
            &mut rt,
            "let ifib(n) = while i < n using { let a = 0; let b = 1; let i = 0; a } do { let next = a + b; a = b; b = next; i = i + 1; a }",
        )
        .unwrap();
        run_bench(
            &mut rt,
            "ifib(80) x 1000",
            "while k < 1000 using { let k = 0; let last = 0; last } do { last = ifib(80); k = k + 1; last }",
        );

        // 4. Closure counter called 100000x
        eval_str(
            &mut rt,
            "let make_counter() = { let c = 0; let inc() = { c = c + 1; c }; inc }",
        )
        .unwrap();
        eval_str(&mut rt, "let next = make_counter()").unwrap();
        run_bench(
            &mut rt,
            "closure counter x 100000",
            "while i < 100000 using { let i = 0; let last = 0; last } do { last = next(); i = i + 1; last }",
        );
    }
}
