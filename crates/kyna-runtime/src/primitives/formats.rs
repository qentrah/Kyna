use super::conversion::*;
use super::{arity, closure, fail, object, FromValue, Object, Text, Value};

pub fn service_json_parse(s: Text) -> Value {
    service_value(service_result(kyna_services::json_parse(&s)))
}
fn json_descriptor(shape: Object) -> Result<ServiceData, ServiceData> {
    encode_service_data(&shape.into(), false).map_err(|(_, message)| kyna_services::json!({
        "ok": false, "value": null,
        "error": {"kind":"invalid_shape","operation":"json.decode","path":"$","message":message},
    }))
}
pub fn service_json_decode(s: Text, shape: Object) -> Object {
    let outcome = match json_descriptor(shape) {
        Ok(shape) => kyna_services::json_decode(&s, &shape),
        Err(error) => error,
    };
    Object::from_value(service_value(outcome))
}
pub fn service_json_prepare(shape: Object) -> Object {
    let validator = json_descriptor(shape).map(|data| kyna_services::JsonValidator::prepare(&data));
    object(vec![(
        "decode".into(),
        closure(1, vec![], move |_, _, _, args| {
            arity(1, args.len());
            let Value::Text(source) = &args[0] else {
                fail("K5100", "prepared decode expects JSON text");
            };
            service_value(match &validator {
                Ok(prepared) => prepared.decode(source),
                Err(error) => error.clone(),
            })
        }),
    )])
}
pub fn service_json_stringify(v: Value) -> Text {
    service_result(service_data(&v)).to_string().into()
}
pub fn service_read_json(path: Text) -> Value {
    let source = std::fs::read_to_string(&*path)
        .unwrap_or_else(|e| fail("KFS2007", &format!("read JSON file '{path}': {e}")));
    service_json_parse(source.into())
}
pub fn service_write_json(path: Text, value: Value) -> bool {
    let data = service_json_stringify(value);
    std::fs::write(&*path, data.as_bytes())
        .unwrap_or_else(|e| fail("KFS2008", &format!("write JSON file '{path}': {e}")));
    true
}
pub fn service_toml_parse(s: Text) -> Object {
    Object::from_value(service_value(service_result(kyna_services::toml_parse(&s))))
}
pub fn service_toml_stringify(o: Object) -> Text {
    let data = service_data(&o.into()).unwrap_or_else(|(_, m)| fail("KFORMAT1002", &m));
    service_result(kyna_services::toml_stringify(&data)).into()
}
pub fn service_xml_parse(s: Text) -> Object {
    Object::from_value(service_value(service_result(kyna_services::xml_parse(&s))))
}
pub fn service_xml_stringify(o: Object) -> Text {
    let data = service_data(&o.into()).unwrap_or_else(|(_, m)| fail("KFORMAT1102", &m));
    service_result(kyna_services::xml_stringify(&data)).into()
}
