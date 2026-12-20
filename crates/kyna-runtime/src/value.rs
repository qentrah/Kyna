use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};
use std::fmt::{self, Display};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Null;
impl Display for Null {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("null")
    }
}

#[derive(Clone, Default)]
pub struct Array(Rc<RefCell<Vec<Value>>>);
#[derive(Clone, Default)]
pub struct Object(Rc<RefCell<BTreeMap<Text, Value>>>, Option<Rc<Class>>);
struct Class {
    name: Text,
    methods: BTreeMap<Text, Value>,
}
pub struct Closure {
    arity: usize,
    captured: Vec<usize>,
    call: Box<ClosureFn>,
    future: std::cell::OnceCell<Rc<FutureControl>>,
}
pub fn closure<F: Fn(&Value, &Globals, usize, Vec<Value>) -> Value + 'static>(
    arity: usize,
    captured: Vec<usize>,
    call: F,
) -> Value {
    let c = Rc::new(Closure {
        arity,
        captured,
        call: Box::new(call),
        future: Default::default(),
    });
    track_node(WeakNode::Closure(Rc::downgrade(&c)));
    Value::Closure(c)
}
type ClosureFn = dyn Fn(&Value, &Globals, usize, Vec<Value>) -> Value;
pub struct BoundMethod {
    object: Object,
    target: Value,
}
fn bind_method(object: Object, target: Value) -> Value {
    let method = Rc::new(BoundMethod { object, target });
    track_node(WeakNode::Bound(Rc::downgrade(&method)));
    Value::Bound(method)
}

pub type Callable = fn(&Globals, usize, Vec<Value>) -> Value;

#[derive(Clone)]
pub enum Value {
    Null(Null),
    Int(i64),
    Uint(u64),
    Single(f32),
    Bytes(Rc<[u8]>),
    Char(char),
    Float(Float),
    Bool(bool),
    Text(Text),
    Array(Array),
    Object(Object),
    Closure(Rc<Closure>),
    Function(usize, usize, Callable),
    Bound(Rc<BoundMethod>),
}

pub fn array(values: Vec<Value>) -> Array {
    let data = Rc::new(RefCell::new(values));
    track_node(WeakNode::Array(Rc::downgrade(&data)));
    Array(data)
}
pub fn object(values: Vec<(Text, Value)>) -> Object {
    make_object(values.into_iter().collect(), None)
}
fn make_object(fields: BTreeMap<Text, Value>, class: Option<Rc<Class>>) -> Object {
    let data = Rc::new(RefCell::new(fields));
    let error = class.as_ref().is_some_and(|c| c.name.as_ref() == "Error");
    track_node(WeakNode::Object(Rc::downgrade(&data), error));
    Object(data, class)
}

pub fn instance(name: &str, fields: Vec<(Text, Value)>, methods: Vec<(&str, Value)>) -> Object {
    make_object(
        fields.into_iter().collect(),
        Some(Rc::new(Class {
            name: name.into(),
            methods: methods.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        })),
    )
}

impl PartialEq for Array {
    fn eq(&self, rhs: &Self) -> bool {
        Rc::ptr_eq(&self.0, &rhs.0)
    }
}
impl PartialEq for Object {
    fn eq(&self, rhs: &Self) -> bool {
        Rc::ptr_eq(&self.0, &rhs.0)
    }
}
impl PartialEq for Value {
    fn eq(&self, rhs: &Self) -> bool {
        match (self, rhs) {
            (Self::Null(_), Self::Null(_)) => true,
            (Self::Uint(a), Self::Uint(b)) => a == b,
            (Self::Single(a), Self::Single(b)) => a == b,
            (Self::Bytes(a), Self::Bytes(b)) => a == b,
            (Self::Int(a), Self::Int(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Int(a), Self::Float(b)) => a == b,
            (Self::Float(a), Self::Int(b)) => a == b,
            (Self::Char(a), Self::Char(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Array(a), Self::Array(b)) => a == b,
            (Self::Object(a), Self::Object(b)) => a == b,
            (Self::Closure(a), Self::Closure(b)) => Rc::ptr_eq(a, b),
            (Self::Bound(a), Self::Bound(b)) => Rc::ptr_eq(a, b),
            (Self::Function(a, ..), Self::Function(b, ..)) => a == b,
            _ => false,
        }
    }
}

impl Value {
    pub fn name(&self) -> &str {
        match self {
            Self::Null(_) => "null",
            Self::Uint(_) => "u64",
            Self::Single(_) => "f32",
            Self::Bytes(_) => "bytes",
            Self::Int(_) => "int",
            Self::Char(_) => "char",
            Self::Float(_) => "float",
            Self::Bool(_) => "bool",
            Self::Text(_) => "str",
            Self::Array(_) => "array",
            Self::Object(o) => o.1.as_ref().map_or("object", |c| c.name.as_ref()),
            Self::Closure(c) if c.future.get().is_some() => "Future",
            Self::Closure(..) | Self::Function(..) | Self::Bound(..) => "func",
        }
    }

    fn display_with(
        &self,
        f: &mut fmt::Formatter<'_>,
        seen: &mut HashSet<*const RefCell<Vec<Value>>>,
    ) -> fmt::Result {
        match self {
            Self::Null(v) => Display::fmt(v, f),
            Self::Uint(v) => Display::fmt(v,f),
            Self::Single(v) => Display::fmt(v,f),
            Self::Bytes(v) => write!(f,"{v:?}"),
            Self::Int(v) => Display::fmt(v, f),
            Self::Char(c) => Display::fmt(c, f),
            Self::Float(v) => Display::fmt(v, f),
            Self::Bool(v) => Display::fmt(v, f),
            Self::Text(v) => Display::fmt(v, f),
            Self::Array(v) => v.display_with(f, seen),
            Self::Object(v) => Display::fmt(v, f),
            Self::Closure(..) => f.write_str("<closure>"),
            Self::Bound(m) => {
                if let Value::Function(id, ..) = m.target {
                    write!(f, "<bound method @{id}>")
                } else {
                    f.write_str("<bound method>")
                }
            }
            Self::Function(id, ..) => write!(f, "<func @{id}>"),
        }
    }
}

impl Object {
    /// Copy the current fields so host code can re-enter Kyna without borrowing the object.
    pub fn fields(&self) -> BTreeMap<Text,Value> {
        self.0.borrow().clone()
    }
}

impl Array {
    /// Copy the current elements, preserving the identity of nested Kyna values.
    pub fn elements(&self) -> Vec<Value> {
        self.0.borrow().clone()
    }

    fn display_with(
        &self,
        f: &mut fmt::Formatter<'_>,
        seen: &mut HashSet<*const RefCell<Vec<Value>>>,
    ) -> fmt::Result {
        let id = Rc::as_ptr(&self.0);
        if !seen.insert(id) {
            return f.write_str("<cycle>");
        }
        f.write_str("[")?;
        for (i, value) in self.0.borrow().iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            value.display_with(f, seen)?;
        }
        seen.remove(&id);
        f.write_str("]")
    }
}
impl Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.display_with(f, &mut HashSet::new())
    }
}
impl Display for Array {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.display_with(f, &mut HashSet::new())
    }
}
impl Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let class = self.1.as_ref().map_or("object", |c| c.name.as_ref());
        if class == "Error" {
            if let Some(Value::Text(message)) = self.0.borrow().get("message") {
                return f.write_str(message);
            }
        }
        write!(f, "<{class}>")
    }
}

pub trait FromValue {
    fn from_value(v: Value) -> Self;
}
macro_rules! value_type {
    ($ty:ty,$variant:ident,$name:literal) => {
        impl From<$ty> for Value {
            fn from(v: $ty) -> Self {
                Value::$variant(v)
            }
        }
        impl FromValue for $ty {
            fn from_value(v: Value) -> Self {
                if let Value::$variant(value) = v {
                    value
                } else {
                    fail(
                        "KRT2200",
                        &format!("expected '{}', got '{}'", $name, v.name()),
                    )
                }
            }
        }
    };
}
value_type!(i64, Int, "int");
value_type!(char, Char, "char");
value_type!(Float, Float, "float");
value_type!(bool, Bool, "bool");
value_type!(Text, Text, "str");
value_type!(Array, Array, "array");
value_type!(Object, Object, "object");
value_type!(Null, Null, "null");
impl FromValue for Value {
    fn from_value(v: Value) -> Self {
        v
    }
}
pub fn coerce<T: FromValue>(v: Value) -> T {
    T::from_value(v)
}

pub fn coerce_num(value: Value) -> Value {
    if !matches!(value, Value::Int(_) | Value::Float(_) | Value::Uint(_) | Value::Single(_)) {
        fail("KRT2200", &format!("expected 'num', got '{}'", value.name()));
    }
    value
}

pub fn coerce_union(value: Value, arms: &[impl AsRef<str>]) -> Value {
    let actual = match &value {
        Value::Object(_) => "object",
        _ => value.name(),
    };
    if !arms.iter().any(|arm| {
        let arm = arm.as_ref();
        if let Value::Int(n) = &value {
            match arm {
                "i8" => return i8::try_from(*n).is_ok(),
                "i16" => return i16::try_from(*n).is_ok(),
                "i32" => return i32::try_from(*n).is_ok(),
                "u8" => return u8::try_from(*n).is_ok(),
                "u16" => return u16::try_from(*n).is_ok(),
                "u32" => return u32::try_from(*n).is_ok(),
                _ => {}
            }
        }
        arm == "any" || arm == actual ||
            (arm == "num" && matches!(value, Value::Int(_) | Value::Float(_) | Value::Uint(_) | Value::Single(_)))
    }) {
        let expected = arms.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(" | ");
        fail("KRT2200", &format!("expected '{expected}', got '{}'", value.name()));
    }
    value
}

pub fn coerce_optional(value: Value, expected: &str) -> Value {
    let actual = match &value {
        Value::Object(_) => "object",
        _ => value.name(),
    };
    if !matches!(value, Value::Null(_))
        && expected.strip_suffix('?') != Some(actual)
        && !(expected == "num?" && matches!(value, Value::Int(_) | Value::Float(_) | Value::Uint(_) | Value::Single(_)))
    {
        fail("KRT2200", &format!("expected '{expected}', got '{}'", value.name()));
    }
    value
}

pub fn invoke(globals: &Globals, f: Value, depth: usize, args: Vec<Value>) -> Value {
    match f {
        Value::Closure(ref c) => (c.call)(&f, globals, depth, args),
        Value::Function(_, _, call) => call(globals, depth, args),
        Value::Bound(m) => {
            let mut args = args;
            args.insert(0, Value::Object(m.object.clone()));
            invoke(globals, m.target.clone(), depth, args)
        }
        _ => fail(
            "KVM2007",
            &format!("value of type '{}' is not callable", f.name()),
        ),
    }
}
pub fn function_arity(f: &Value) -> usize {
    match f {
        Value::Closure(c) => c.arity,
        Value::Function(_, arity, _) => *arity,
        Value::Bound(m) => function_arity(&m.target).saturating_sub(1),
        _ => fail("KCOL1001", "expected a function"),
    }
}

pub fn arity(expected: usize, actual: usize) {
    if expected != actual {
        fail(
            "KVM2007",
            &format!("function expects {expected} arguments, got {actual}"),
        );
    }
}
pub fn type_of(v: Value) -> Text {
    v.name().into()
}
pub fn to_string(v: Value) -> Text {
    v.to_string().into()
}
pub fn user_error(v: Value) -> Null {
    fail_with("KRT2300", &v.to_string(), v)
}

pub fn as_float(x: &Value) -> Float {
    match x {
        Value::Uint(x) => Float(*x as f64),
        Value::Single(x) => Float((*x).into()),
        Value::Int(x) => Float(*x as f64),
        Value::Float(x) => *x,
        _ => fail("KRT2200", "operator requires numeric operands"),
    }
}
pub fn dynamic_add(a: Value, b: Value) -> Value {
    if let (Value::Uint(x),Value::Uint(y))=(&a,&b){return Value::Uint(x.checked_add(*y).unwrap_or_else(||numeric_range("u64")));}
    if let (Value::Single(x),Value::Single(y))=(&a,&b){return Value::Single(x+y);}
    match (&a, &b) {
        (Value::Text(prefix), Value::Int(n)) => Value::Text(text_with_prefix(prefix, n)),
        (Value::Text(_), _) | (_, Value::Text(_)) => Value::Text(format!("{a}{b}").into()),
        (Value::Int(x), Value::Int(y)) => add(*x, *y).into(),
        _ => float_add(as_float(&a), as_float(&b)).into(),
    }
}
pub fn dynamic_sub(a: Value, b: Value) -> Value {
    if let (Value::Uint(x),Value::Uint(y))=(&a,&b){return Value::Uint(x.checked_sub(*y).unwrap_or_else(||numeric_range("u64")));}
    if let (Value::Single(x),Value::Single(y))=(&a,&b){return Value::Single(x-y);}
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        subtract(*x, *y).into()
    } else {
        float_sub(as_float(&a), as_float(&b)).into()
    }
}
pub fn dynamic_mul(a: Value, b: Value) -> Value {
    if let (Value::Uint(x),Value::Uint(y))=(&a,&b){return Value::Uint(x.checked_mul(*y).unwrap_or_else(||numeric_range("u64")));}
    if let (Value::Single(x),Value::Single(y))=(&a,&b){return Value::Single(x*y);}
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        multiply(*x, *y).into()
    } else {
        float_mul(as_float(&a), as_float(&b)).into()
    }
}
pub fn dynamic_div(a: Value, b: Value) -> Value {
    if let (Value::Single(x),Value::Single(y))=(&a,&b){return Value::Single(x/y);}
    divide(as_float(&a), as_float(&b)).into()
}
pub fn dynamic_rem(a: Value, b: Value) -> Value {
    if let (Value::Uint(x),Value::Uint(y))=(&a,&b){return Value::Uint(x.checked_rem(*y).unwrap_or_else(||fail("KRT2201","remainder by zero")));}
    if let (Value::Int(x), Value::Int(y)) = (a, b) {
        remainder(x, y).into()
    } else {
        fail("KRT2202", "remainder requires integer operands")
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        match (self, b) {
            (Value::Uint(x), Value::Uint(y)) => x.partial_cmp(y),
            (Value::Single(x), Value::Single(y)) => x.partial_cmp(y),
            (Value::Int(x), Value::Int(y)) => x.partial_cmp(y),
            (Value::Int(x), Value::Float(y)) => x.partial_cmp(y),
            (Value::Float(x), Value::Int(y)) => x.partial_cmp(y),
            (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
            _ => fail("KRT2200", "comparison requires numeric operands"),
        }
    }
}

/// Each executable session owns its globals and associated native callbacks.
#[derive(Clone, Default)]
pub struct Globals(Rc<RefCell<Vec<Option<Value>>>>, Rc<RefCell<std::collections::VecDeque<Value>>>, Rc<RefCell<Option<Rc<FutureControl>>>>);
impl Globals {
    /// Create an embedded closure which can only run against these global bindings.
    pub fn session_closure<F>(&self, arity:usize, captured: Vec<usize>, call:F) -> Value
    where F: Fn(&Value,&Globals,usize,Vec<Value>)->Value + 'static {
        let owner = Rc::downgrade(&self.0);
        closure(arity,captured,move |this,globals,depth,args| {
            if !std::ptr::eq(owner.as_ptr(), Rc::as_ptr(&globals.0)) {
                fail("KNATIVE1005", "callback belongs to a different Kyna session");
            }
            call(this,globals,depth,args)
        })
    }
    pub fn get(&self, id: usize) -> Value {
        self.0
            .borrow()
            .get(id)
            .and_then(Option::clone)
            .unwrap_or_else(|| fail("KRT1000", "global binding is uninitialized"))
    }
    pub fn set(&self, id: usize, v: Value) {
        let mut slots = self.0.borrow_mut();
        if slots.len() <= id {
            slots.resize(id + 1, None);
        }
        slots[id] = Some(v);
    }
}

pub fn log(values: Vec<Value>) -> Null {
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            print!(" ");
        }
        print!("{v}");
    }
    println!();
    Null
}

impl Value {
    pub fn truthy(&self) -> bool {
        match self {
            Self::Null(_) => false,
            Self::Bool(v) => *v,
            Self::Int(v) => *v != 0,
            Self::Float(v) => v.0 != 0.0,
            _ => true,
        }
    }
}
