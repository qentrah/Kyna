// A session owns its ready queue. Tasks hold weak session references so a
// queued future cannot keep an abandoned session alive.
#[derive(Clone, Copy, PartialEq)]
enum FutureState {
    Pending,
    Queued,
    Running,
    Ready,
    Failed,
    Cancelled,
}
// Keep clock access behind the timer's callbacks. Modules without timers
// can then link without importing a clock, even when they use the queue.
struct Timer {
    remaining: Box<dyn Fn() -> Duration>,
    wait: fn(Duration),
}
#[cfg(not(target_arch = "wasm32"))]
fn make_timer(ms: u64) -> Timer {
    let due = Instant::now()
        .checked_add(Duration::from_millis(ms))
        .unwrap_or_else(|| fail("KRT2204", "delay is too large"));
    Timer {
        remaining: Box::new(move || due.saturating_duration_since(Instant::now())),
        wait: std::thread::sleep,
    }
}
#[cfg(target_arch = "wasm32")]
fn make_timer(ms: u64) -> Timer {
    #[link(wasm_import_module = "kyna")]
    extern "C" {
        fn now_ms() -> u64;
        fn wait_ms(ms: u64);
    }
    // Both host functions take only scalar arguments and borrow no Wasm memory.
    let due = unsafe { now_ms() }
        .checked_add(ms)
        .unwrap_or_else(|| fail("KRT2204", "delay is too large"));
    Timer {
        remaining: Box::new(move || Duration::from_millis(due.saturating_sub(unsafe { now_ms() }))),
        wait: |d| unsafe { wait_ms(d.as_millis() as u64) },
    }
}
struct FutureControl {
    state: std::cell::Cell<FutureState>,
    ticks: std::cell::Cell<u8>,
    start: RefCell<Option<Box<dyn FnOnce() -> Timer>>>,
    timer: RefCell<Option<Timer>>,
    // Keep arguments visible to the cycle collector until dispatch.
    slot: Capture<Value>,
    inputs: Vec<Capture<Value>>,
}
fn future_control(value: &Value) -> &Rc<FutureControl> {
    if let Value::Closure(c) = value {
        if let Some(control) = c.future.get() {
            return control;
        }
    }
    fail("KRT2200", "expected a future")
}
pub fn defer_call(globals: &Globals, target: Value, args: Vec<Value>) -> Value {
    let control = Rc::new(FutureControl {
        state: std::cell::Cell::new(FutureState::Pending),
        ticks: Default::default(),
        start: Default::default(),
        timer: RefCell::new(None),
        slot: capture(target),
        inputs: args.into_iter().map(capture).collect(),
    });
    let roots = std::iter::once(control.slot.id())
        .chain(control.inputs.iter().map(Capture::id))
        .collect();
    let task = globals.session_closure(0, roots, move |this, g, depth, args| {
        arity(0, args.len());
        let c = future_control(this);
        if c.state.get() == FutureState::Pending
            && (c.timer.borrow().is_some() || c.start.borrow().is_some())
        {
            schedule(g, depth, this.clone());
        }
        while c.state.get() == FutureState::Queued {
            if !run_next(g, depth) {
                fail("KRT2302", "future belongs to another scheduler");
            }
        }
        match c.state.get() {
            FutureState::Ready => return c.slot.get(),
            FutureState::Failed => raise_error(c.slot.get()),
            FutureState::Cancelled => fail("KRT2303", "future cancelled"),
            FutureState::Running => fail("KRT2302", "future cannot await itself"),
            FutureState::Pending => c.state.set(FutureState::Running),
            FutureState::Queued => unreachable!(),
        }
        let args = c
            .inputs
            .iter()
            .map(|input| {
                let v = input.get();
                input.set(Null.into());
                v
            })
            .collect();
        let parent = g.2.replace(Some(c.clone()));
        let result = guard(|| Flow::Return(invoke(g, c.slot.get(), depth, args)));
        g.2.replace(parent);
        if c.state.get() == FutureState::Cancelled {
            fail("KRT2303", "future cancelled");
        }
        match result {
            Flow::Return(value) => {
                c.slot.set(value.clone());
                c.state.set(FutureState::Ready);
                value
            }
            Flow::Throw(error) => {
                c.slot.set(error.clone());
                c.state.set(FutureState::Failed);
                raise_error(error)
            }
            _ => unreachable!(),
        }
    });
    let Value::Closure(f) = &task else {
        unreachable!()
    };
    f.future.set(control).unwrap_or_else(|_| unreachable!());
    task
}
pub fn schedule(g: &Globals, _depth: usize, task: Value) -> Value {
    let c = future_control(&task);
    if c.state.get() == FutureState::Pending {
        if let Some(start) = c.start.take() {
            c.timer.replace(Some(start()));
        }
        c.state.set(FutureState::Queued);
        g.1.borrow_mut().push_back(task.clone());
    }
    task
}
pub fn cancel(g: &Globals, _depth: usize, task: Value) -> bool {
    let c = future_control(&task);
    if !matches!(
        c.state.get(),
        FutureState::Pending | FutureState::Queued | FutureState::Running
    ) {
        return false;
    }
    c.state.set(FutureState::Cancelled);
    c.timer.take();
    c.start.take();
    g.1.borrow_mut().retain(|item| item != &task);
    c.slot.set(Null.into());
    for input in &c.inputs {
        input.set(Null.into());
    }
    true
}
/// Timers share the task queue. Wait only when no other task is ready.
pub fn delay(g: &Globals, _depth: usize, ms: i64) -> Value {
    if ms < 0 {
        fail("KRT2204", "delay requires nonnegative milliseconds");
    }
    let task = defer_call(g, closure(0, vec![], |_, _, _, _| Null.into()), vec![]);
    future_control(&task)
        .timer
        .replace(Some(make_timer(ms as u64)));
    task
}
fn check_cancelled(g: &Globals) {
    if g.2
        .borrow()
        .as_ref()
        .is_some_and(|c| c.state.get() == FutureState::Cancelled)
    {
        fail("KRT2303", "future cancelled");
    }
}
pub fn run_next(g: &Globals, depth: usize) -> bool {
    let ran = dispatch(g, depth, true);
    check_cancelled(g);
    ran
}
pub fn yield_task(g: &Globals, depth: usize) -> Null {
    check_cancelled(g);
    dispatch(g, depth, false);
    check_cancelled(g);
    Null
}
pub fn loop_checkpoint(g: &Globals, depth: usize) {
    let active = g.2.borrow();
    let Some(c) = active.as_ref() else { return };
    let tick = c.ticks.get().wrapping_add(1);
    c.ticks.set(tick);
    if tick == 0 || c.state.get() == FutureState::Cancelled {
        drop(active);
        yield_task(g, depth);
    }
}
fn dispatch(g: &Globals, depth: usize, blocking: bool) -> bool {
    // Nested dispatch uses the native stack. Leave further automatic
    // yields to the outer tasks when a long queue contains CPU work.
    if !blocking && depth >= 48 {
        return false;
    }
    let task = loop {
        let mut queue = g.1.borrow_mut();
        if queue.is_empty() {
            return false;
        }
        let mut earliest: Option<(Duration, fn(Duration))> = None;
        let ready = queue.iter().position(|task| {
            let timer = future_control(task).timer.borrow();
            let Some(timer) = timer.as_ref() else {
                return true;
            };
            let left = (timer.remaining)();
            if earliest.is_none_or(|(best, _)| left < best) {
                earliest = Some((left, timer.wait));
            }
            left.is_zero()
        });
        if let Some(i) = ready {
            break queue.remove(i).unwrap();
        }
        if !blocking {
            return false;
        }
        drop(queue);
        let (left, wait) = earliest.unwrap();
        wait(left);
    };
    future_control(&task).timer.take();
    future_control(&task).state.set(FutureState::Pending);
    // The future retains its failure. Only an await rethrows it to the caller.
    guard(|| Flow::Return(invoke(g, task, depth + 1, vec![])));
    true
}
pub fn run_tasks(g: &Globals, depth: usize) -> Null {
    while run_next(g, depth) {}
    Null
}

// Only owned OS data crosses threads. Kyna values and exception handling
// stay on the session thread. Start work on first schedule or await.
fn io_task<T: Send + 'static>(
    g: &Globals,
    work: impl FnOnce() -> T + Send + 'static,
    finish: impl Fn(T) -> Value + 'static,
) -> Value {
    type Job = Box<dyn FnOnce() + Send>;
    static POOL: OnceLock<std::sync::mpsc::SyncSender<Job>> = OnceLock::new();
    let result = Rc::new(RefCell::new(None));
    let output = result.clone();
    let task = defer_call(
        g,
        closure(0, vec![], move |_, _, _, _| {
            let value = output
                .borrow_mut()
                .take()
                .unwrap_or_else(|| fail("KRT2304", "I/O worker queue full or unavailable"));
            finish(value)
        }),
        vec![],
    );
    future_control(&task).start.replace(Some(Box::new(move || {
        let pool = POOL.get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(256);
            let rx = std::sync::Arc::new(std::sync::Mutex::new(rx));
            for _ in 0..4 {
                let rx = rx.clone();
                let _ = std::thread::Builder::new().spawn(move || loop {
                    let job = rx.lock().unwrap().recv();
                    match job {
                        Ok(run) => run(),
                        Err(_) => break,
                    }
                });
            }
            tx
        });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let _ = pool.try_send(Box::new(move || {
            let _ = tx.send(work());
        }));
        Timer {
            remaining: Box::new(move || match rx.try_recv() {
                Ok(value) => {
                    result.replace(Some(value));
                    Duration::ZERO
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => Duration::from_millis(1),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Duration::ZERO,
            }),
            wait: std::thread::sleep,
        }
    })));
    task
}
pub fn read_file_async(g: &Globals, _depth: usize, path: Text) -> Value {
    let name = path.to_string();
    io_task(
        g,
        move || fs::read(name),
        move |data| {
            let bytes = data.unwrap_or_else(|_| {
                fail(
                    "KFS2001",
                    &format!("read file '{path}': path is missing or permission was denied"),
                )
            });
            decode_file(bytes).into()
        },
    )
}
pub fn write_file_async(g: &Globals, _depth: usize, path: Text, content: Text) -> Value {
    let name = path.to_string();
    let text = content.to_string();
    io_task(
        g,
        move || fs::write(name, text),
        move |result| {
            result.unwrap_or_else(|e| fail("KFS2002", &format!("write file '{path}': {e}")));
            true.into()
        },
    )
}
