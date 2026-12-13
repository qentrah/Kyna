use super::conversion::service_result;
use super::responses::{service_fields, service_outgoing, ServiceBody, ServiceReply};
use super::{
    arity, array, closure, fail, guard, invoke, make_object, service_json_parse, Flow, Globals,
    Null, Object, Rc, Text, Value,
};
use std::collections::BTreeMap;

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

impl ServiceHandler {
    fn params(&self, path: &str) -> Option<kyna_services::server::Fields> {
        if self.pattern.as_ref() == path && !path.contains(':') {
            return Some(BTreeMap::new());
        }
        kyna_services::server::route_params(&self.pattern, path)
    }
}

fn service_request_object(
    incoming: &mut kyna_services::server::Incoming,
    route: &ServiceHandler,
    stream: Option<kyna_services::server::BodyStream>,
) -> Object {
    // Only immutable keys and exact route text are shared across requests.
    thread_local! {
        static KEYS: [Text; 5] = ["method", "path", "headers", "bearerToken", "query"].map(Text::from);
    }
    let [method_key, path_key, headers_key, bearer_key, query_key] = KEYS.with(Clone::clone);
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
    let path = if incoming.path == route.pattern.as_ref() {
        route.pattern.clone()
    } else {
        incoming.path.as_str().into()
    };
    let mut fields = BTreeMap::new();
    fields.insert(
        query_key,
        service_fields(std::mem::take(&mut incoming.query)),
    );
    fields.insert(path_key, Value::Text(path));
    fields.insert(method_key, Value::Text(incoming.method.as_str().into()));
    fields.insert(
        headers_key,
        service_fields(std::mem::take(&mut incoming.headers)),
    );
    fields.insert(bearer_key, bearer);
    if let Some(reader) = stream {
        let summary = reader.clone();
        fields.insert(
            "readSummary".into(),
            closure(0, vec![], move |_, _, _, args| {
                arity(0, args.len());
                let (bytes, checksum) = service_result(summary.read_summary());
                super::object(vec![
                    ("bytes".into(), Value::Int(bytes as i64)),
                    ("checksum".into(), Value::Int(checksum as i64)),
                ])
                .into()
            }),
        );
        let cursor = reader.clone();
        fields.insert(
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
        );
        fields.insert(
            "cancel".into(),
            closure(0, vec![], move |_, _, _, args| {
                arity(0, args.len());
                reader.cancel();
                Null.into()
            }),
        );
    } else {
        thread_local! {
            static BODY_KEYS: [Text; 3] = ["body", "text", "json"].map(Text::from);
        }
        let [body_key, text_key, json_key] = BODY_KEYS.with(Clone::clone);
        let body: Text = if incoming.body.is_empty() {
            Text::default()
        } else {
            std::mem::take(&mut incoming.body).into()
        };
        let text = body.clone();
        fields.insert(
            text_key,
            closure(0, vec![], move |_, _, _, args| {
                arity(0, args.len());
                text.clone().into()
            }),
        );
        fields.insert(body_key, body.clone().into());
        fields.insert(
            json_key,
            closure(0, vec![], move |_, _, _, args| {
                arity(0, args.len());
                service_json_parse(body.clone())
            }),
        );
    }
    make_object(fields, None)
}

pub(super) fn service_dispatch(
    g: &Globals,
    depth: usize,
    routes: &[ServiceRoute],
    mut incoming: kyna_services::server::Incoming,
    mut stream: Option<kyna_services::server::BodyStream>,
) -> ServiceReply {
    use kyna_services::server::Outgoing;
    // Materialize the request only for the first matching handler. All middleware
    // and the final handler still receive the same mutable object.
    let mut request = None;
    for entry in routes {
        let route = match entry {
            ServiceRoute::Mount(files) => {
                if matches!(incoming.method.as_str(), "GET" | "HEAD") {
                    if let Some(reply) = files.lookup(&incoming.path) {
                        return reply.map_body(ServiceBody::Owned);
                    }
                }
                continue;
            }
            ServiceRoute::Handler(route) => route,
        };
        let params = if route.method == "*" {
            None
        } else {
            if route.method != incoming.method {
                continue;
            }
            let Some(params) = route.params(&incoming.path) else {
                continue;
            };
            Some(service_fields(params))
        };
        let request = request
            .get_or_insert_with(|| service_request_object(&mut incoming, route, stream.take()));
        if let Some(params) = params {
            thread_local! { static PARAMS: Text = "params".into(); }
            request
                .0
                .borrow_mut()
                .insert(PARAMS.with(Clone::clone), params);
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
            _ => return Outgoing::text(500, "internal server error").map_body(ServiceBody::Owned),
        }
    }
    Outgoing::text(404, "not found").map_body(ServiceBody::Owned)
}

#[test]
fn http_dispatch_preserves_middleware_mutations_and_retained_requests() {
    use super::member;
    let globals = Globals::default();
    let middleware = closure(1, vec![], |_, globals, _, args| {
        let Value::Object(request) = &args[0] else {
            panic!()
        };
        request.0.borrow_mut().insert("body".into(), Value::Int(42));
        globals.set(0, args[0].clone());
        Null.into()
    });
    let handler = closure(1, vec![], |_, globals, _, args| {
        assert!(globals.get(0) == args[0]);
        assert!(matches!(member(args[0].clone(), "body"), Value::Int(42)));
        member(args[0].clone(), "path")
    });
    let route = |method, pattern: &str, handler| {
        ServiceRoute::Handler(ServiceHandler {
            method,
            pattern: pattern.into(),
            handler,
        })
    };
    let routes = [route("*", "*", middleware), route("GET", "/items", handler)];
    let mut retained = None;
    for path in ["/items", "/items/"] {
        let mut headers = BTreeMap::from([("Authorization".into(), "Bearer   abc".into())]);
        if path.ends_with('/') {
            headers.insert("authorization".into(), "Bearer xyz".into());
        }
        let incoming = kyna_services::server::Incoming {
            method: "GET".into(),
            path: path.into(),
            headers,
            query: BTreeMap::new(),
            body: String::new(),
        };
        let reply = service_dispatch(&globals, 0, &routes, incoming, None);
        assert_eq!(reply.body.as_ref(), path);
        let token = member(globals.get(0), "bearerToken");
        if path.ends_with('/') {
            assert!(matches!(token, Value::Null(_)));
        } else {
            assert!(matches!(token, Value::Text(text) if text.as_ref() == "abc"));
        }
        if let Some(previous) = retained.replace(globals.get(0)) {
            assert!(previous != globals.get(0));
            assert_eq!(member(previous, "path").to_string(), "/items");
        }
    }
}
