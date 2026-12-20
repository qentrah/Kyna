use super::conversion::service_result;
use super::dispatch::{service_dispatch, ServiceHandler, ServiceRoute};
use super::{
    closure, fail, guard, member, object, track_capture, Flow, Globals, NodeId, Null, Object, Rc,
    RefCell, Text, TraceCapture, Value,
};

type Routes = Rc<RefCell<Rc<Vec<ServiceRoute>>>>;

impl TraceCapture for RefCell<Rc<Vec<ServiceRoute>>> {
    fn visit_values(&self, visit: &mut dyn FnMut(&Value)) {
        let routes = self.borrow();
        // A dispatch snapshot shares the vector's handler references. Keep those
        // references external roots until the snapshot drops or a write splits it.
        if Rc::strong_count(&routes) > 1 {
            return;
        }
        for route in routes.iter() {
            if let ServiceRoute::Handler(route) = route {
                visit(&route.handler);
            }
        }
    }

    fn clear(&self) {
        self.take();
    }
}

fn registration(routes: &Routes, routes_id: NodeId) -> Vec<(Text, Value)> {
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
            closure(count, vec![routes_id], move |_, _, _, args| {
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
        closure(2, vec![routes_id], move |_, _, _, args| {
            let [Value::Text(prefix), Value::Text(directory)] = args.as_slice() else {
                fail("KHTTP1105", "app.mount expects a URL prefix and directory");
            };
            let files = service_result(kyna_services::StaticFiles::load(prefix, directory));
            Rc::make_mut(&mut *mounts.borrow_mut()).push(ServiceRoute::Mount(Rc::new(files)));
            Null.into()
        }),
    ));
    server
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
    let routes_id = track_capture(&routes);
    let mut server = registration(&routes, routes_id);
    let worker_host = host.clone();
    let existing = routes.clone();
    server.push((
        "listenWorkers".into(),
        closure(2, vec![routes_id], move |_, _, depth, args| {
            let [Value::Int(count), Value::Function(_, 1, setup)] = args.as_slice() else {
                fail(
                    "KHTTP1109",
                    "listenWorkers expects a count and a native top-level setup(router) function",
                );
            };
            if !existing.borrow().is_empty() {
                fail(
                    "KHTTP1109",
                    "register all worker routes and middleware inside setup(router)",
                );
            }
            // Only the generated function pointer crosses threads. Create the
            // session, router and every captured value inside the worker.
            let setup = *setup;
            service_result(kyna_services::server::listen_workers(
                &worker_host,
                port,
                streaming,
                usize::try_from(*count).unwrap_or(0),
                move || {
                    let globals = Globals::default();
                    let local = Routes::default();
                    let local_id = track_capture(&local);
                    let router = object(registration(&local, local_id));
                    if let Flow::Throw(error) =
                        guard(|| Flow::Return(setup(&globals, depth + 1, vec![router.into()])))
                    {
                        return Err((
                            "KHTTP1110",
                            format!("worker setup failed: {}", member(error, "message")),
                        ));
                    }
                    if local.borrow().is_empty() {
                        return Err(("KHTTP1110", "worker setup registered no routes".into()));
                    }
                    Ok(move |incoming, stream| {
                        let snapshot = local.borrow().clone();
                        service_dispatch(&globals, depth, &snapshot, incoming, stream)
                    })
                },
            ));
            Null.into()
        }),
    ));
    server.push((
        "listen".into(),
        closure(0, vec![routes_id], move |_, g, depth, args| {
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
