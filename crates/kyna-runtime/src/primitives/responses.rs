use super::{make_object, service_json_stringify, Object, Text, Value};
use std::collections::BTreeMap;

pub fn service_reply_options(body: Value, options: Object) -> Object {
    let fields = options.0.borrow();
    let status = fields.get("status").cloned().unwrap_or(Value::Int(200));
    let headers = fields.get("headers").cloned();
    drop(fields);
    service_reply_fields(body, status, headers)
}
pub fn service_reply(body: Value) -> Object {
    service_reply_fields(body, Value::Int(200), None)
}

fn service_reply_fields(body: Value, status: Value, headers: Option<Value>) -> Object {
    thread_local! {
        static KEYS: [Text; 3] = ["status", "headers", "body"].map(Text::from);
    }
    let [status_key, headers_key, body_key] = KEYS.with(Clone::clone);
    let mut fields = BTreeMap::new();
    fields.insert(status_key, status);
    fields.insert(
        headers_key,
        headers.unwrap_or_else(|| make_object(BTreeMap::new(), None).into()),
    );
    fields.insert(body_key, body);
    make_object(fields, None)
}

fn service_response(status: i64, body: Text, key: &str, value: Text) -> Object {
    let mut headers = BTreeMap::new();
    headers.insert(key.into(), value.into());
    service_reply_fields(
        body.into(),
        status.into(),
        Some(make_object(headers, None).into()),
    )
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
    // The host map is already sorted. Insert from the end to avoid scanning
    // existing keys in the common single-node map.
    let mut values = BTreeMap::new();
    for (key, value) in fields.into_iter().rev() {
        values.insert(key.into(), Value::Text(value.into()));
    }
    make_object(values, None).into()
}

pub(super) enum ServiceBody {
    Shared(Text),
    Owned(String),
}

impl AsRef<str> for ServiceBody {
    fn as_ref(&self) -> &str {
        match self {
            Self::Shared(text) => text,
            Self::Owned(text) => text,
        }
    }
}

pub(super) type ServiceReply = kyna_services::server::Outgoing<ServiceBody>;

pub(super) fn service_outgoing(value: Value) -> ServiceReply {
    let o = match value {
        Value::Object(o) => o,
        Value::Text(text) => return ServiceReply::new(200, ServiceBody::Shared(text)),
        other => return ServiceReply::new(200, ServiceBody::Owned(other.to_string())),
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
    let body = match fields.get("body") {
        Some(Value::Text(text)) => ServiceBody::Shared(text.clone()),
        Some(other) => ServiceBody::Owned(other.to_string()),
        None => ServiceBody::Owned(String::new()),
    };
    let mut reply = ServiceReply::new(status, body);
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

#[test]
fn http_reply_shares_text_and_formats_other_values() {
    let text: Text = "Kyna\0λ".into();
    let direct = service_outgoing(Value::Text(text.clone()));
    let wrapped = service_outgoing(service_reply(Value::Text(text.clone())).into());
    for reply in [direct, wrapped] {
        assert_eq!(reply.body.as_ref(), &*text);
        assert_eq!(reply.body.as_ref().as_ptr(), text.as_ptr());
    }
    let number = service_outgoing(service_reply(Value::Int(42)).into());
    assert_eq!(number.body.as_ref(), "42");
    let empty = service_outgoing(super::object(vec![]).into());
    assert_eq!(empty.body.as_ref(), "");
}
