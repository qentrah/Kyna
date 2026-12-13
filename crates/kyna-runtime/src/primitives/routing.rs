use super::conversion::*;
use super::responses::{service_fields, service_outgoing};
use super::{
    arity, array, closure, fail, guard, invoke, object, service_json_parse, Flow, Globals, Null,
    Object, Rc, RefCell, Text, Value,
};

#[derive(Clone)]
enum ServiceRoute {
    Mount(Rc<kyna_services::StaticFiles>),
    Handler(ServiceHandler),
}

#[derive(Clone)]
struct ServiceHandler {
    method: &'static str,
    pattern: Text,
    handler: Value,
}

fn service_dispatch(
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

pub fn service_server() -> Object {
    service_server_options(object(vec![]))
}
pub fn service_server_options(options: Object) -> Object {
    let fields = options.0.borrow();
    let streaming = match fields.get("streamBody") {
        None => false,
        Some(Value::Bool(enabled)) => *enabled,
        _ => fail("KHTTP1106", "streamBody must be a boolean"),
    };
    let host = std::env::var("KYNA_SERVER_HOST")
        .ok()
        .unwrap_or_else(|| match fields.get("host") {
            Some(Value::Text(addr)) => addr.to_string(),
            _ => "127.0.0.1".to_owned(),
        });
    let port = if let Ok(value) = std::env::var("KYNA_SERVER_PORT") {
        value
            .parse::<u16>()
            .ok()
            .filter(|&n| n != 0)
            .unwrap_or_else(|| {
                fail(
                    "KHTTP1104",
                    "KYNA_SERVER_PORT must be an integer from 1 to 65535",
                )
            })
    } else if let Some(Value::Int(n)) = fields.get("port") {
        u16::try_from(*n).unwrap_or_else(|_| fail("KHTTP1104", "invalid server port"))
    } else {
        3000
    };
    let routes = Rc::new(RefCell::new(Rc::new(Vec::<ServiceRoute>::new())));
    let mut server = Vec::new();
    for (key, method) in [
        ("get", "GET"),
        ("post", "POST"),
        ("put", "PUT"),
        ("patch", "PATCH"),
        ("delete", "DELETE"),
        ("use", "*"),
    ] {
        let routes = routes.clone();
        let middleware = method == "*";
        let count = if middleware { 1 } else { 2 };
        server.push((
            key.into(),
            closure(count, vec![], move |_, _, _, args| {
                let invalid = || {
                    if middleware {
                        fail("KHTTP1102", "app.use expects a middleware function")
                    } else {
                        fail("KHTTP1101", "route registration expects a path and handler")
                    }
                };
                if args.len() != count {
                    invalid();
                }
                let pattern = if middleware {
                    "*".into()
                } else if let Value::Text(path) = &args[0] {
                    path.clone()
                } else {
                    invalid();
                    unreachable!()
                };
                let handler = args[count - 1].clone();
                if !matches!(
                    handler,
                    Value::Function(..) | Value::Bound(..) | Value::Closure(..)
                ) {
                    invalid();
                }
                Rc::make_mut(&mut *routes.borrow_mut()).push(ServiceRoute::Handler(
                    ServiceHandler {
                        method,
                        pattern,
                        handler,
                    },
                ));
                Null.into()
            }),
        ));
    }
    let mounts = routes.clone();
    server.push((
        "mount".into(),
        closure(2, vec![], move |_, _, _, args| {
            let [Value::Text(prefix), Value::Text(directory)] = args.as_slice() else {
                fail("KHTTP1105", "app.mount expects a URL prefix and directory");
            };
            let files = service_result(kyna_services::StaticFiles::load(prefix, directory));
            Rc::make_mut(&mut *mounts.borrow_mut()).push(ServiceRoute::Mount(Rc::new(files)));
            Null.into()
        }),
    ));
    server.push((
        "listen".into(),
        closure(0, vec![], move |_, g, depth, args| {
            if !args.is_empty() {
                fail("KHTTP1103", "app.listen expects no arguments")
            }
            service_result(kyna_services::server::listen_with_body(
                &host,
                port,
                streaming,
                |incoming, stream| {
                    // A handler may register another route, which applies to subsequent requests.
                    let snapshot = routes.borrow().clone();
                    service_dispatch(g, depth, &snapshot, incoming, stream)
                },
            ));
            Null.into()
        }),
    ));
    object(server)
}
