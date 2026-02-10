use crate::value::Value;

pub trait NativeFunction {
    fn name(&self) -> &str;
    fn arity(&self) -> usize;
    fn call(&mut self, args: &[Value]) -> anyhow::Result<Value>;
}

pub struct NativeFunctionBuilder<F>
where
    F: FnMut(&[Value]) -> anyhow::Result<Value>,
{
    arity: usize,
    name: &'static str,
    callback: F,
}

impl<F> NativeFunction for NativeFunctionBuilder<F>
where
    F: FnMut(&[Value]) -> anyhow::Result<Value>,
{
    fn arity(&self) -> usize {
        self.arity
    }
    fn name(&self) -> &str {
        self.name
    }
    fn call(&mut self, args: &[Value]) -> anyhow::Result<Value> {
        (self.callback)(args)
    }
}

impl<F> NativeFunctionBuilder<F>
where
    F: FnMut(&[Value]) -> anyhow::Result<Value>,
{
    pub fn new(name: &'static str, arity: usize, callback: F) -> Self {
        Self {
            arity,
            name,
            callback,
        }
    }
}
