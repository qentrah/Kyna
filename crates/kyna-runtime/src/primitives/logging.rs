use super::{service_json_stringify, Null, Text, Value};

fn structured_log(level: &str, message: Text, fields: Option<Value>) -> Null {
    let message = service_json_stringify(message.into());
    if let Some(value) = fields {
        let fields = service_json_stringify(value);
        println!("{{\"level\":\"{level}\",\"msg\":{message},\"fields\":{fields}}}");
    } else {
        println!("{{\"level\":\"{level}\",\"msg\":{message}}}");
    }
    Null
}
pub fn service_info(message: Text) -> Null {
    structured_log("info", message, None)
}
pub fn service_warn(message: Text) -> Null {
    structured_log("warn", message, None)
}
pub fn service_error(message: Text) -> Null {
    structured_log("error", message, None)
}
pub fn service_info_fields(message: Text, fields: Value) -> Null {
    structured_log("info", message, Some(fields))
}
pub fn service_warn_fields(message: Text, fields: Value) -> Null {
    structured_log("warn", message, Some(fields))
}
pub fn service_error_fields(message: Text, fields: Value) -> Null {
    structured_log("error", message, Some(fields))
}
