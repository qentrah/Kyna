use super::conversion::*;
use super::responses::{service_fields, service_outgoing};
use super::{
    arity, array, closure, fail, guard, invoke, object, service_json_parse, Flow, Globals, Null,
    Rc, Text, Value,
};

#[derive(Clone)]
pub(super) enum ServiceRoute {
    Mount(Rc<kyna_services::StaticFiles>),
    Handler(ServiceHandler),
}

#[derive(Clone)]
pub(super) struct ServiceHandler {
    pub(super) method: &'static str,
    pub(super) pattern: Text,
    pub(super) handler: Value,
}

pub(super) fn service_dispatch(
    g: &Globals,
    depth: usize,
    routes: &[ServiceRoute],
    incoming: kyna_services::server::Incoming,
    stream: Option<kyna_services::server::BodyStream>,
) -> kyna_services::server::Outgoing {
    use kyna_services::server::{route_params, Outgoing};
    let body: Text = incoming.body.into();
    let text = body.clone();
    let mut auth = incoming
        .headers
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case("authorization"));
    let bearer = auth
        .next()
        .and_then(|(_, value)| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim_start_matches(' '))
        .filter(|token| {
            !token.is_empty() && !token.chars().any(char::is_whitespace) && auth.next().is_none()
        })
        .map(|token| Value::Text(token.into()))
        .unwrap_or(Value::Null(Null));
    let mut fields = vec![
        (
            "method".into(),
            Value::Text(incoming.method.as_str().into()),
        ),
        ("path".into(), Value::Text(incoming.path.as_str().into())),
        ("headers".into(), service_fields(incoming.headers)),
        ("bearerToken".into(), bearer),
        ("query".into(), service_fields(incoming.query)),
    ];
    if let Some(reader) = stream {
        let cursor = reader.clone();
        fields.push((
            "read".into(),
            closure(1, vec![], move |_, _, _, args| {
                let [Value::Int(n)] = args.as_slice() else {
                    fail("KHTTP1106", "request.read expects a byte count");
                };
                let bytes = service_result(cursor.read(usize::try_from(*n).unwrap_or(0)));
                array(
                    bytes
                        .into_iter()
                        .map(|b| Value::Int(i64::from(b)))
                        .collect(),
                )
                .into()
            }),
        ));
        fields.push((
            "cancel".into(),
            closure(0, vec![], move |_, _, _, args| {
                arity(0, args.len());
                reader.cancel();
                Null.into()
            }),
        ));
    } else {
        fields.extend([
            ("body".into(), body.clone().into()),
            (
                "text".into(),
                closure(0, vec![], move |_, _, _, args| {
                    arity(0, args.len());
                    text.clone().into()
                }),
            ),
            (
                "json".into(),
                closure(0, vec![], move |_, _, _, args| {
                    arity(0, args.len());
                    service_json_parse(body.clone())
                }),
            ),
        ]);
    }
    let request = object(fields);
    for entry in routes {
        let route = match entry {
            ServiceRoute::Mount(files) => {
                if matches!(incoming.method.as_str(), "GET" | "HEAD") {
                    if let Some(reply) = files.lookup(&incoming.path) {
                        return reply;
                    }
                }
                continue;
            }
            ServiceRoute::Handler(route) => route,
        };
        if route.method != "*" {
            if route.method != incoming.method {
                continue;
            }
            let Some(params) = route_params(&route.pattern, &incoming.path) else {
                continue;
            };
            let fields = service_fields(params);
            request.0.borrow_mut().insert("params".into(), fields);
        }
        match guard(|| {
            Flow::Return(invoke(
                g,
                route.handler.clone(),
                depth + 1,
                vec![request.clone().into()],
            ))
        }) {
            Flow::Return(Value::Null(_)) if route.method == "*" => (),
            Flow::Return(value) => return service_outgoing(value),
            _ => return Outgoing::text(500, "internal server error"),
        }
    }
    Outgoing::text(404, "not found")
}
