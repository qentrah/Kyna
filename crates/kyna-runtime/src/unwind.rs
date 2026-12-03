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
thread_local! {
    static PENDING:RefCell<Option<Value>>=const{RefCell::new(None)};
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
    HANDLERS.with(|n| n.set(n.get() + 1));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    HANDLERS.with(|n| n.set(n.get() - 1));
    match outcome {
        Ok(flow) => flow,
        Err(marker) if marker.is::<LanguageException>() => {
            Flow::Throw(PENDING.with_borrow_mut(|p| p.take().unwrap()))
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
    if !has_error_handler() {
        report_error(&member(v.clone(), "code").to_string(), &member(v, "message").to_string());
    }
    PENDING.with_borrow_mut(|p| *p = Some(v));
    std::panic::resume_unwind(Box::new(LanguageException))
}
