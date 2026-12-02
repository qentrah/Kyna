//! Typed functions provided by a Rust host to an in-process Kyna session.
use crate::{evaluator::checked, frontend::Type};
use kyna_runtime as rt;
pub use rt::{array, object, Array, Float, Null, Object, Text, Value};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostType {
    Int,
    Float,
    Bool,
    Char,
    Text,
    Null,
    Array,
    Object,
    Any,
    Void,
}
impl From<HostType> for Type {
    fn from(ty: HostType) -> Self {
        match ty {
            HostType::Int => Self::Int,
            HostType::Float => Self::Float,
            HostType::Bool => Self::Bool,
            HostType::Char => Self::Char,
            HostType::Text => Self::Text,
            HostType::Null => Self::Null,
            HostType::Array => Self::Array,
            HostType::Object => Self::Object,
            HostType::Any => Self::Any,
            HostType::Void => Self::Void,
        }
    }
}

/// Borrowed access to invoke a Kyna callback during the current host call.
pub struct HostContext<'a> {
    pub(crate) globals: &'a rt::Globals,
    pub(crate) depth: usize,
}
impl HostContext<'_> {
    pub fn call(&self, function: Value, args: Vec<Value>) -> Result<Value, String> {
        match rt::guard(|| {
            rt::Flow::Return(rt::native_callback(
                self.globals,
                function,
                self.depth + 1,
                args,
            ))
        }) {
            rt::Flow::Return(value) => Ok(value),
            rt::Flow::Throw(error) => Err(format!(
                "{}: {}",
                rt::member(error.clone(), "code"),
                rt::member(error, "message")
            )),
            _ => unreachable!(),
        }
    }
}

type Callback = dyn Fn(&HostContext<'_>, &[Value]) -> Result<Value, String>;

#[derive(Clone)]
pub(crate) struct HostFunction {
    pub name: String,
    pub params: Vec<Type>,
    pub result: Type,
    pub callback: Rc<Callback>,
}
impl HostFunction {
    pub fn invoke(&self, context: &HostContext<'_>, args: Vec<Value>) -> Value {
        rt::arity(self.params.len(), args.len());
        let args = args
            .into_iter()
            .zip(&self.params)
            .map(|(v, ty)| checked(*ty, v))
            .collect::<Vec<_>>();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            rt::guard(|| match (self.callback)(context, &args) {
                Ok(result) => rt::Flow::Return(checked(self.result, result)),
                Err(message) => rt::fail("KNATIVE1005", &message),
            })
        }));
        match outcome {
            Ok(rt::Flow::Return(value)) => value,
            Ok(rt::Flow::Throw(error)) => rt::raise_error(error),
            Ok(_) => unreachable!(),
            Err(_) => rt::fail(
                "KNATIVE1005",
                &format!("host function '{}' panicked", self.name),
            ),
        }
    }
}
