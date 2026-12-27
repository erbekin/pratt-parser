use crate::{constbl::ConstantTable, value::Value};

pub trait NativeFunction {
    fn name(&self) -> &str;
    fn arity(&self) -> usize;
    fn call(&mut self, args: &[Value], constants: &ConstantTable) -> anyhow::Result<Value>;
}

pub struct NativeFunctionBuilder<F>
where
    F: FnMut(&[Value], &ConstantTable) -> anyhow::Result<Value>,
{
    arity: usize,
    name: &'static str,
    callback: F,
}

impl<F> NativeFunction for NativeFunctionBuilder<F>
where
    F: FnMut(&[Value], &ConstantTable) -> anyhow::Result<Value>,
{
    fn arity(&self) -> usize {
        self.arity
    }
    fn name(&self) -> &str {
        self.name
    }
    fn call(&mut self, args: &[Value], constants: &ConstantTable) -> anyhow::Result<Value> {
        (self.callback)(args, constants)
    }
}

impl<F> NativeFunctionBuilder<F>
where
    F: FnMut(&[Value], &ConstantTable) -> anyhow::Result<Value>,
{
    pub fn new(name: &'static str, arity: usize, callback: F) -> Self {
        Self {
            arity,
            name,
            callback,
        }
    }
}

pub mod core_functions {
    use std::collections::HashMap;

    use crate::{constbl::ConstantId, native::NativeFunctionBuilder, runtime::RuntimeBuilder, value::Value};

    pub fn define_all(builder: &mut RuntimeBuilder) {
        native_sqrt(builder);
        native_type_str(builder);
        native_clock(builder);
        native_print(builder);
    }

    fn intern_meta_type_strings(builder: &mut RuntimeBuilder) -> HashMap<&'static str, ConstantId> {
        use crate::value::consts::*;
        let mut map = HashMap::new();
        for s in [
            VALUE_META_TYPE_INT,
            VALUE_META_TYPE_FLOAT,
            VALUE_META_TYPE_BOOL,
            VALUE_META_TYPE_STRING,
            VALUE_META_TYPE_UNIT,
            VALUE_META_TYPE_FUNCTION,
            VALUE_META_TYPE_NATIVE_FUNCTION,
        ] {
            map.insert(s, builder.add_intern_string(s.to_owned()));
        }
        map
    }

    fn native_type_str(builder: &mut RuntimeBuilder) {
        let cid_map = intern_meta_type_strings(builder);
        builder.define_native(NativeFunctionBuilder::new("typestr", 1, move |args, _constants| {
            let v = &args[0];
            let cid = cid_map.get(v.meta_type()).expect("native_type_str this was intern string");
            Ok(Value::String(*cid))
        }))
    }

    fn native_sqrt(builder: &mut RuntimeBuilder) {
        builder.define_native(NativeFunctionBuilder::new("sqrt", 1, |args, _constants| {
            let v = &args[0];
            match v {
                Value::Float(f) => {
                    Ok(Value::Float(f.sqrt()))
                }
                t => {
                    Err(anyhow::anyhow!("sqrt: expected type <float> got {}", t.meta_type()))
                }
            }
        }));
    }

    fn native_clock(builder: &mut RuntimeBuilder) {
        builder.define_native(NativeFunctionBuilder::new("clock", 0, |_args, _constants| {
            let duration = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| anyhow::anyhow!("clock: {}", e))?;
            Ok(Value::Float(duration.as_secs_f64()))
        }));
    }

    fn native_print(builder: &mut RuntimeBuilder) {
        builder.define_native(NativeFunctionBuilder::new("print", 1, |args, constants| {
            let v = &args[0];
            match v {
                Value::String(cid) => {
                    let s = constants
                        .get(*cid)
                        .ok_or_else(|| anyhow::anyhow!("print: interned string not found"))?;
                    eprintln!("{}", s);
                }
                other => {
                    eprintln!("{}", other);
                }
            }
            Ok(Value::Unit)
        }));
    }
}
