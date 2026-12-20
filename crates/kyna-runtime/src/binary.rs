// Bytes have no mutable view. Both conversions copy the payload.
pub fn bytes_from_array(a: Array) -> Value {
    let bytes: Vec<u8> =
        a.0.borrow()
            .iter()
            .map(|v| {
                u8::try_from(coerce::<i64>(v.clone()))
                    .unwrap_or_else(|_| fail("KRT2204", "invalid byte"))
            })
            .collect();
    Value::Bytes(bytes.into())
}
pub fn bytes_to_array(v: Value) -> Array {
    let Value::Bytes(bytes) = v else {
        fail("KRT2200", "expected bytes")
    };
    array(bytes.iter().map(|&b| Value::Int(b.into())).collect())
}
pub fn utf8_encode(s: Text) -> Value {
    Value::Bytes(s.as_bytes().into())
}
pub fn utf8_decode(v: Value) -> Text {
    let Value::Bytes(bytes) = v else {
        fail("KRT2200", "expected bytes")
    };
    std::str::from_utf8(&bytes)
        .unwrap_or_else(|err| {
            fail(
                "KTEXT2001",
                &format!("invalid UTF-8 at byte {}", err.valid_up_to()),
            )
        })
        .into()
}
fn numeric_range(target: &str) -> ! {
    fail("KRT2204", &format!("numeric value outside {target} range"))
}
pub fn to_u64(v: Value) -> Value {
    Value::Uint(match v {
        Value::Uint(n) => n,
        Value::Int(n) => u64::try_from(n).unwrap_or_else(|_| numeric_range("u64")),
        Value::Single(n) => return to_u64(Float(n.into()).into()),
        Value::Float(Float(x))
            if x.fract() == 0.0 && (0.0..18446744073709551616.0).contains(&x) =>
        {
            x as u64
        }
        Value::Float(_) => numeric_range("u64"),
        _ => fail("KRT2200", "expected a number"),
    })
}
pub fn to_i64(v: Value) -> i64 {
    match v {
        Value::Uint(n) => i64::try_from(n).unwrap_or_else(|_| numeric_range("int")),
        Value::Int(n) => n,
        Value::Single(n) => to_i64(Float(n.into()).into()),
        Value::Float(Float(x))
            if x.fract() == 0.0 && (-9223372036854775808.0..9223372036854775808.0).contains(&x) =>
        {
            x as i64
        }
        Value::Float(_) => numeric_range("int"),
        _ => fail("KRT2200", "expected a number"),
    }
}
pub fn to_f64(v: Value) -> Float {
    as_float(&v)
}
pub fn to_f32(v: Value) -> Value {
    let n = match v {
        Value::Int(n) => n as f32,
        Value::Uint(n) => n as f32,
        Value::Single(n) => n,
        Value::Float(Float(n)) => {
            if n.is_finite() && (n as f32).is_infinite() {
                numeric_range("f32");
            }
            n as f32
        }
        _ => fail("KRT2200", "expected a number"),
    };
    Value::Single(n)
}
pub fn negate_single(v: Value) -> Value {
    let Value::Single(n) = v else {
        fail("KRT2200", "expected f32")
    };
    Value::Single(-n)
}
