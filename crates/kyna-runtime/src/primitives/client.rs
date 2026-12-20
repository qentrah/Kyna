use super::conversion::*;
use super::{
    closure, fail, instance, member, object, service_json_parse, FromValue, Null, Object, Text,
    Value,
};

fn request_response(
    url: Text,
    options: Option<Object>,
) -> Result<Object, kyna_services::RequestError> {
    let options = match options {
        Some(fields) => service_data(&fields.into())?,
        None => ServiceData::Object(Default::default()),
    };
    let data = kyna_services::request(&url, &options)?;
    Ok(fetch_response(data))
}
pub fn service_fetch_url_async(g:&super::Globals,d:usize,url:Text)->Value {
    service_fetch_async(g,d,url,object(vec![]))
}
pub fn service_fetch_async(g:&super::Globals,_depth:usize,url:Text,options:Object)->Value {
    let url=url.to_string();
    let options=service_data(&options.into());
    super::io_task(g,move || kyna_services::request(&url,&options?), |result| {
        fetch_response(result.unwrap_or_else(|e|fail(e.code,&e.message))).into()
    })
}
fn fetch_response(data:ServiceData)->Object {
    let response = Object::from_value(service_value(data));
    // Reuse the converted text without retaining the response in its own closures.
    let body = match response.0.borrow().get("__kynaResponseBody") {
        Some(Value::Text(text)) => text.clone(),
        _ => unreachable!("service response must contain a text body"),
    };
    let text = body.clone();
    // Creating a closure can run the collector, which reads live object maps.
    let read_text = closure(0, vec![], move |_, _, _, _| Value::Text(text.clone()));
    let read_json = closure(0, vec![], move |_, _, _, _| {
        service_json_parse(body.clone())
    });
    response.0.borrow_mut().insert("text".into(), read_text);
    response.0.borrow_mut().insert("json".into(), read_json);
    response
}
pub fn service_fetch_url(url: Text) -> Object {
    request_response(url, None).unwrap_or_else(|error| fail(error.code, &error.message))
}
pub fn service_fetch(url: Text, options: Object) -> Object {
    request_response(url, Some(options)).unwrap_or_else(|error| fail(error.code, &error.message))
}
pub fn service_try_url(url: Text) -> Object {
    service_try_fetch(url, object(vec![]))
}
pub fn service_try_fetch(url: Text, options: Object) -> Object {
    let (ok, response, error) = match request_response(url, Some(options)) {
        Ok(r) => (member(r.clone().into(), "ok"), r.into(), Null.into()),
        Err(error) => (
            false.into(),
            Null.into(),
            instance(
                "Error",
                vec![
                    ("code".into(), Value::Text(error.code.into())),
                    ("message".into(), Value::Text(error.message.into())),
                    ("cause".into(), Null.into()),
                ],
                vec![],
            )
            .into(),
        ),
    };
    object(vec![
        ("ok".into(), ok),
        ("response".into(), response),
        ("error".into(), error),
    ])
}
pub fn service_request_url(url: Text) -> Object {
    service_request(url, object(vec![]))
}
pub fn service_request(url: Text, options: Object) -> Object {
    let (ok, value, error) = match request_response(url, Some(options)) {
        Ok(response) => (true, response.into(), Null.into()),
        Err(error) => (
            false,
            Null.into(),
            object(vec![
                ("kind".into(), Value::Text(error.kind.into())),
                ("operation".into(), Value::Text("http.request".into())),
                ("code".into(), Value::Text(error.code.into())),
                ("message".into(), Value::Text(error.message.into())),
            ])
            .into(),
        ),
    };
    object(vec![
        ("ok".into(), ok.into()),
        ("value".into(), value),
        ("error".into(), error),
    ])
}
pub fn service_response_text(o: Object) -> Text {
    let fields = o.0.borrow();
    match (
        fields.get("__kynaResponse"),
        fields.get("__kynaResponseBody"),
    ) {
        (Some(Value::Bool(true)), Some(Value::Text(body))) => body.clone(),
        _ => fail("KNET2100", "responseText requires a fetch response"),
    }
}
pub fn service_response_json(o: Object) -> Value {
    service_json_parse(service_response_text(o))
}
pub fn service_http_get(url: Text) -> Text {
    service_response_text(service_fetch_url(url))
}
pub fn service_fetch_text(url: Text) -> Text {
    kyna_services::get_text(&url)
        .unwrap_or_else(|error| fail(error.code, &error.message))
        .into()
}
pub fn service_parse_ip(text: Text) -> Value {
    kyna_services::parse_ip(&text)
        .map(|v| Value::Text(v.into()))
        .unwrap_or_else(|| Null.into())
}
