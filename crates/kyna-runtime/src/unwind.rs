pub fn fail(code: &str, message: &str) -> ! {
    fail_with(code, message, Null.into())
}

// Only the thread-local payload crosses a native Kyna try block. resume_unwind
// bypasses the Rust panic hook, so handled language errors produce no stderr.
pub enum Flow {
    Next,
    Return(Value),
    Break(usize),
    Continue(usize),
    Throw(Value),
}
struct LanguageException;
// Keep the failing operation and callers with the pending error. Cleanup may
// change the live stack or even raise and catch a different error.
pub struct ErrorTrace(Vec<(&'static str, Option<&'static Site>)>);
thread_local! {
    static PENDING:RefCell<Option<(Value, ErrorTrace)>>=const{RefCell::new(None)};
    static HANDLERS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
}
// The standalone compiler sets this configuration only after checking that
// the entire generated program has no handler. SDK and Cargo builds can
// execute runtime callbacks that install handlers.
#[inline]
#[allow(unexpected_cfgs)]
fn has_error_handler() -> bool {
    !cfg!(kyna_omit_error_handlers) && HANDLERS.with(|n| n.get()) != 0
}

pub fn guard(body: impl FnOnce() -> Flow) -> Flow {
    guard_with_trace(body).0
}

pub fn guard_with_trace(body: impl FnOnce() -> Flow) -> (Flow, ErrorTrace) {
    HANDLERS.with(|n| n.set(n.get() + 1));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    HANDLERS.with(|n| n.set(n.get() - 1));
    match outcome {
        Ok(flow) => (flow, ErrorTrace(Vec::new())),
        Err(marker) if marker.is::<LanguageException>() => {
            let (error, trace) = PENDING.with_borrow_mut(|p| p.take().unwrap());
            (Flow::Throw(error), trace)
        }
        Err(other) => std::panic::resume_unwind(other),
    }
}
pub fn throw_value(v: Value) -> ! {
    if v.name() == "Error" {
        raise_error(v)
    }
    let message = v.to_string();
    fail_with("KVM2301", &message, v)
}
fn fail_with(code: &str, message: &str, cause: Value) -> ! {
    if !has_error_handler() {
        report_error(code, message);
    }
    let err = instance(
        "Error",
        vec![
            ("code".into(), Value::Text(code.into())),
            ("message".into(), Value::Text(message.into())),
            ("cause".into(), cause),
        ],
        Vec::new(),
    );
    raise_error(err.into())
}
pub fn raise_error(v: Value) -> ! {
    let trace = ErrorTrace(CALLS.with_borrow(Clone::clone));
    propagate_error(v, trace)
}

pub fn propagate_error(v: Value, trace: ErrorTrace) -> ! {
    if !has_error_handler() {
        CALLS.with_borrow_mut(|calls| *calls = trace.0);
        report_error(&member(v.clone(), "code").to_string(), &member(v, "message").to_string());
    }
    PENDING.with_borrow_mut(|p| *p = Some((v, trace)));
    std::panic::resume_unwind(Box::new(LanguageException))
}
