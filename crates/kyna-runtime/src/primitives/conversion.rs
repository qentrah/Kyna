use super::{array, fail, object, Float, HashSet, Null, Rc, Value};

pub(super) use kyna_services::Data as ServiceData;

pub(super) fn service_result<T>(result: kyna_services::Result<T>) -> T {
    result.unwrap_or_else(|(code, message)| fail(code, &message))
}
pub(super) fn service_data(value: &Value) -> kyna_services::Result<ServiceData> {
    encode_service_data(value, true)
}
pub(super) fn encode_service_data(
    value: &Value,
    skip_callable_fields: bool,
) -> kyna_services::Result<ServiceData> {
    fn encode(
        value: &Value,
        active: &mut HashSet<*const ()>,
        skip_callable_fields: bool,
    ) -> kyna_services::Result<ServiceData> {
        if active.len() > 256 {
            return Err(("K5101", "document nesting exceeds 256 levels".into()));
        }
        Ok(match value {
            Value::Null(_) => ServiceData::Null,
            Value::Char(c) => ServiceData::String(c.to_string()),
            Value::Text(s) => ServiceData::String(s.to_string()),
            Value::Uint(i)=>(*i).into(),
Value::Bytes(b)=>ServiceData::Array(b.iter().map(|x|(*x).into()).collect()),
Value::Single(x) if x.is_finite()=>(*x).into(),
Value::Single(_)=>return Err(("K5101","JSON cannot encode a non-finite number".into())),
Value::Int(i) => (*i).into(),
            Value::Float(f) if f.0.is_finite() => f.0.into(),
            Value::Float(_) => {
                return Err(("K5101", "JSON cannot encode a non-finite number".into()))
            }
            Value::Bool(b) => (*b).into(),
            Value::Array(a) => {
                let key = Rc::as_ptr(&a.0).cast();
                if !active.insert(key) {
                    return Err(("K5101", "JSON cannot encode a cyclic array".into()));
                }
                let list =
                    a.0.borrow()
                        .iter()
                        .map(|v| encode(v, active, skip_callable_fields))
                        .collect::<Result<Vec<_>, _>>()?;
                active.remove(&key);
                ServiceData::Array(list)
            }
            Value::Object(o) => {
                let key = Rc::as_ptr(&o.0).cast();
                if !active.insert(key) {
                    return Err(("K5101", "JSON cannot encode a cyclic object".into()));
                }
                let mut fields = kyna_services::json!({});
                for (k, v) in o.0.borrow().iter() {
                    if skip_callable_fields
                        && matches!(
                            v,
                            Value::Function(..) | Value::Closure(..) | Value::Bound(..)
                        )
                    {
                        continue;
                    }
                    fields[&**k] = encode(v, active, skip_callable_fields)?;
                }
                active.remove(&key);
                fields
            }
            _ => {
                return Err((
                    "K5101",
                    format!(
                        "value of type '{}' cannot be converted to JSON",
                        value.name()
                    ),
                ))
            }
        })
    }
    encode(value, &mut HashSet::new(), skip_callable_fields)
}
pub(super) fn service_value(data: ServiceData) -> Value {
    match data {
        ServiceData::Null => Null.into(),
        ServiceData::Bool(b) => b.into(),
        ServiceData::Number(n) => n
            .as_i64()
            .map(Value::Int).or_else(||n.as_u64().map(Value::Uint))
            .unwrap_or_else(|| Float(n.as_f64().unwrap()).into()),
        ServiceData::String(s) => Value::Text(s.into()),
        ServiceData::Array(v) => array(v.into_iter().map(service_value).collect()).into(),
        ServiceData::Object(v) => object(
            v.into_iter()
                .map(|(k, v)| (k.into(), service_value(v)))
                .collect(),
        )
        .into(),
    }
}
