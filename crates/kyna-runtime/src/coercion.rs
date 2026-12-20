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
