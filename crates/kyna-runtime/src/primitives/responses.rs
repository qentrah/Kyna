use super::{object, service_json_stringify, Object, Text, Value};

pub fn service_reply_options(body: Value, options: Object) -> Object {
    let fields = options.0.borrow();
    object(vec![
        (
            "status".into(),
            fields.get("status").cloned().unwrap_or(Value::Int(200)),
        ),
        (
            "headers".into(),
            fields
                .get("headers")
                .cloned()
                .unwrap_or_else(|| object(vec![]).into()),
        ),
        ("body".into(), body),
    ])
}
pub fn service_reply(body: Value) -> Object {
    service_reply_options(body, object(vec![]))
}

fn service_response(status: i64, body: Text, key: &str, value: Text) -> Object {
    object(vec![
        ("status".into(), status.into()),
        (
            "headers".into(),
            object(vec![(key.into(), value.into())]).into(),
        ),
        ("body".into(), body.into()),
    ])
}
pub fn service_reply_json_status(value: Value, status: i64) -> Object {
    service_response(
        status,
        service_json_stringify(value),
        "content-type",
        "application/json; charset=utf-8".into(),
    )
}
pub fn service_reply_json(value: Value) -> Object {
    service_reply_json_status(value, 200)
}
pub fn service_redirect_status(url: Text, status: i64) -> Object {
    service_response(status, "".into(), "location", url)
}
pub fn service_redirect(url: Text) -> Object {
    service_redirect_status(url, 302)
}

pub(super) fn service_fields(fields: kyna_services::server::Fields) -> Value {
    object(
        fields
            .into_iter()
            .map(|(k, v)| (k.into(), Value::Text(v.into())))
            .collect(),
    )
    .into()
}

pub(super) fn service_outgoing(value: Value) -> kyna_services::server::Outgoing {
    use kyna_services::server::Outgoing;
    let Value::Object(o) = value else {
        return Outgoing::text(200, value.to_string());
    };
    let fields = o.0.borrow();
    let status = if let Some(Value::Int(n)) = fields.get("status") {
        *n
    } else {
        200
    };
    let status = u16::try_from(status)
        .ok()
        .filter(|n| (100..=599).contains(n))
        .unwrap_or(500);
    let mut reply = Outgoing::text(
        status,
        fields
            .get("body")
            .map(ToString::to_string)
            .unwrap_or_default(),
    );
    if let Some(Value::Object(headers)) = fields.get("headers") {
        for (key, value) in headers.0.borrow().iter() {
            match value {
                Value::Text(text) => {
                    reply.headers.insert(key.to_string(), text.to_string());
                }
                Value::Array(values) => {
                    for item in values.0.borrow().iter() {
                        if let Value::Text(text) = item {
                            reply
                                .repeated_headers
                                .push((key.to_string(), text.to_string()));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    reply
}
