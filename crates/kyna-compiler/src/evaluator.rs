//! Evaluate checked Kyna operations against the persistent state of a REPL session.
mod builtins;
mod expression;
use crate::frontend::{self, Expr, Function, Program, Stmt, Type};
use crate::host::{HostContext, HostFunction, HostType};
use kyna_runtime::{self as rt, Capture, Flow, Globals, Null, Value};
use std::{collections::HashMap, rc::Rc};
type Locals = HashMap<usize, Capture<Value>>;
type Eval<T> = Result<T, Flow>;

#[derive(Default)]
pub struct Session {
    source: String,
    globals: Globals,
    hosts: Rc<Vec<HostFunction>>,
    #[cfg(feature = "interactive-gui")]
    gui: rt::GuiSession,
}
/// Distinguish rejected input from a checked submission that started executing.
#[derive(Debug)]
pub enum SubmissionError {
    Check(frontend::Diagnostic),
    Runtime(String),
    History(String),
}

impl Session {
    /// Register a checked Rust callback in this session's global namespace.
    pub fn register_host_function(
        &mut self,
        name: &str,
        params: &[HostType],
        result: HostType,
        callback: impl Fn(&HostContext<'_>, &[Value]) -> Result<Value, String> + 'static,
    ) -> Result<(), String> {
        if !frontend::host_name_allowed(name) || self.hosts.iter().any(|f| f.name == name) {
            return Err(format!("invalid or reserved host function name '{name}'"));
        }
        if params.contains(&HostType::Void) {
            return Err("void is only valid as a result type".into());
        }
        let mut hosts = self.hosts.as_ref().clone();
        hosts.push(HostFunction {
            name: name.into(),
            params: params.iter().copied().map(Into::into).collect(),
            result: result.into(),
            callback: Rc::new(callback),
        });
        frontend::parse_with_hosts(&self.source, &hosts).map_err(|e| e.to_string())?;
        self.hosts = Rc::new(hosts);
        Ok(())
    }
    pub fn submit(&mut self, input: &str) -> Result<(), String> {
        self.submit_linked(input, true, None, |_, _| true)
            .map_err(|error| match error {
                SubmissionError::Check(diagnostic) => diagnostic.to_string(),
                SubmissionError::Runtime(message) | SubmissionError::History(message) => message,
            })
    }

    /// Append already linked source. Select initializers by their absolute byte
    /// offset and the start of this submission. A type-only dependency can
    /// become a runtime dependency after its declarations have been checked.
    /// Supply the earliest deferred offset only when resuming such a dependency.
    /// Check diagnostics use coordinates relative to the incoming source.
    pub fn submit_linked(
        &mut self,
        input: &str,
        implicit_terminator: bool,
        deferred_from: Option<usize>,
        mut initialize: impl FnMut(usize, usize) -> bool,
    ) -> Result<(), SubmissionError> {
        #[cfg(feature = "interactive-gui")]
        let _active = self.gui.activate();
        let offset = self.source.len();
        let mut source = format!("{}{input}", self.source);
        if !source.ends_with('\n') {
            source.push('\n');
        }
        let mut parsed = frontend::parse_with_hosts(&source, &self.hosts);
        // Insert a semicolon only for an incomplete, otherwise valid entry.
        // No code executes during either parse.
        if implicit_terminator
            && parsed
                .as_ref()
                .is_err_and(|error| error.start == source.len() && error.message == "expected ';'")
        {
            source.push_str(";\n");
            parsed = frontend::parse_with_hosts(&source, &self.hosts);
        }
        let code = parsed.map_err(|mut d| {
            let previous_lines = self.source.lines().count();
            // A new module declaration can expose an ambiguous write in an
            // earlier submission. Keep its original one-based source line.
            let in_history = d.start < offset;
            if !in_history {
                d.line = d.line.saturating_sub(previous_lines);
            }
            if let Some(origin) = &mut d.binding_origin {
                if origin.start < offset {
                    origin.file = "<repl history>".into();
                } else {
                    origin.start -= offset;
                    origin.end -= offset;
                    origin.line = origin.line.saturating_sub(previous_lines);
                }
            }
            if in_history {
                SubmissionError::History(format!("<repl history>:{d}"))
            } else {
                d.start -= offset;
                d.end = d.end.saturating_sub(offset);
                SubmissionError::Check(d)
            }
        })?;
        let program = Rc::new(SessionProgram {
            code,
            hosts: self.hosts.clone(),
        });
        let first = deferred_from.unwrap_or(offset).min(offset);
        let start = program.body_offsets.partition_point(|at| *at < first);
        let mut frame = Frame::new(program.clone(), &self.globals, 0);
        self.source = source;
        let mut pending = None;
        let flow = guarded(|| {
            for (&at, statement) in program.body_offsets[start..]
                .iter()
                .zip(&program.body[start..])
            {
                if initialize(at, offset) {
                    if at >= offset && matches!(statement, Stmt::DefineGlobal(..)) {
                        pending = Some(at);
                    }
                    frame.statement(statement)?;
                    pending = None;
                }
            }
            Ok(())
        });
        // A throwing initializer never installs its global. Keep completed
        // statements, but do not reserve names from the unexecuted suffix.
        if let Some(at) = pending {
            self.source.truncate(at);
        }
        match flow {
            Flow::Next => Ok(()),
            Flow::Throw(error) => Err(SubmissionError::Runtime(format!(
                "{}: {}",
                rt::member(error.clone(), "code"),
                rt::member(error, "message")
            ))),
            _ => unreachable!("the checker forbids top-level transfers"),
        }
    }
}
fn guarded(body: impl FnOnce() -> Eval<()>) -> Flow {
    rt::guard(|| body().err().unwrap_or(Flow::Next))
}

struct SessionProgram {
    code: Program,
    hosts: Rc<Vec<HostFunction>>,
}
impl std::ops::Deref for SessionProgram {
    type Target = Program;
    fn deref(&self) -> &Self::Target {
        &self.code
    }
}

struct Frame<'g> {
    program: Rc<SessionProgram>,
    globals: &'g Globals,
    depth: usize,
    locals: Locals,
    this: Value,
}
impl<'g> Frame<'g> {
    fn new(program: Rc<SessionProgram>, globals: &'g Globals, depth: usize) -> Self {
        Self {
            program,
            globals,
            depth,
            locals: Locals::new(),
            this: Null.into(),
        }
    }
    fn arguments(&mut self, exprs: &[Expr]) -> Eval<Vec<Value>> {
        exprs.iter().map(|e| self.expr(e)).collect()
    }
    fn function(&self, i: usize) -> Value {
        let p = self.program.clone();
        self.globals
            .session_closure(p.functions[i].params.len(), vec![], move |_, g, d, args| {
                let mut frame = Frame::new(p.clone(), g, d);
                frame.call_index(i, args)
            })
    }
    fn call_index(&mut self, id: usize, args: Vec<Value>) -> Value {
        let program = self.program.clone();
        if let Some(host) = program.hosts.get(id) {
            rt::check_call_depth(self.depth);
            return host.invoke(
                &HostContext {
                    globals: self.globals,
                    depth: self.depth,
                },
                args,
            );
        }
        self.call(&program.functions[id], args)
    }
    fn call(&mut self, f: &Function, args: Vec<Value>) -> Value {
        rt::check_call_depth(self.depth);
        rt::arity(f.params.len(), args.len());
        for (i, (ty, value)) in f.params.iter().zip(args).enumerate() {
            self.locals.insert(i, rt::capture(checked(*ty, value)));
        }
        match self.statements(&f.body) {
            Ok(()) => Null.into(),
            Err(Flow::Return(v)) => checked(f.result, v),
            Err(Flow::Throw(v)) => rt::raise_error(v),
            _ => unreachable!("loop transfer escaped a function"),
        }
    }
    fn statements(&mut self, statements: &[Stmt]) -> Eval<()> {
        for s in statements {
            self.statement(s)?;
        }
        Ok(())
    }
    fn statement(&mut self, s: &Stmt) -> Eval<()> {
        match s {
            Stmt::LetScalarArray(i, _, entries) => {
                let elements = self.arguments(entries)?;
                self.locals
                    .insert(*i, rt::capture(Value::from(rt::array(elements))));
            }
            Stmt::Let(i, e) => {
                let v = self.expr(e)?;
                self.locals.insert(*i, rt::capture(v));
            }
            Stmt::Assign(i, e) => {
                let v = self.expr(e)?;
                self.locals[i].set(v);
            }
            Stmt::DefineGlobal(i, e) | Stmt::AssignGlobal(i, e) => {
                let v = self.expr(e)?;
                self.globals.set(*i, v);
            }
            Stmt::Eval(e) => {
                self.expr(e)?;
            }
            Stmt::Return(e) => return Err(Flow::Return(self.expr(e)?)),
            Stmt::ReturnVoid => return Err(Flow::Return(Null.into())),
            Stmt::Print(exprs) => {
                rt::log(self.arguments(exprs)?);
            }
            Stmt::SetIndex(x, i, v, _, _) => {
                rt::set_index(self.expr(x)?, self.expr(i)?, self.expr(v)?)
            }
            Stmt::SetMember(x, k, v) => rt::set_member(self.expr(x)?, k, self.expr(v)?),
            Stmt::If(c, yes, no) => {
                let yes_branch = rt::coerce::<bool>(self.expr(c)?);
                self.statements(if yes_branch { yes } else { no })?;
            }
            Stmt::Loop {
                id,
                condition,
                body,
                step,
            } => loop {
                if let Some(c) = condition {
                    if !rt::coerce::<bool>(self.expr(c)?) {
                        break;
                    }
                }
                match self.statements(body) {
                    Err(Flow::Break(i)) if i == *id => break,
                    Err(Flow::Continue(i)) if i == *id => (),
                    outcome => outcome?,
                }
                if let Some(step) = step {
                    self.statement(step)?;
                }
            },
            Stmt::Break(i) => return Err(Flow::Break(*i)),
            Stmt::Continue(i) => return Err(Flow::Continue(*i)),
            Stmt::Block(body) => self.statements(body)?,
            Stmt::Site(_) => {}
            Stmt::Throw(e) => rt::throw_value(self.expr(e)?),
            Stmt::Try {
                body,
                catch,
                finally,
            } => {
                let mut result = guarded(|| self.statements(body));
                if let (Flow::Throw(error), Some((i, handler))) = (&result, catch) {
                    self.locals.insert(*i, rt::capture(error.clone()));
                    result = guarded(|| self.statements(handler));
                }
                let after = guarded(|| self.statements(finally));
                if !matches!(after, Flow::Next) {
                    result = after;
                }
                if let Flow::Throw(e) = result {
                    rt::raise_error(e);
                }
                if !matches!(result, Flow::Next) {
                    return Err(result);
                }
            }
        }
        Ok(())
    }
}
pub(crate) fn checked(ty: Type, v: Value) -> Value {
    let valid = match ty {
        Type::Optional(_) => return rt::coerce_optional(v, &ty.to_string()),
        Type::Num => return rt::coerce_num(v),
        Type::Int => matches!(v, Value::Int(_)),
        Type::Char => matches!(v, Value::Char(_)),
        Type::Float => matches!(v, Value::Float(_)),
        Type::Bool => matches!(v, Value::Bool(_)),
        Type::Text => matches!(v, Value::Text(_)),
        Type::Void | Type::Null => matches!(v, Value::Null(_)),
        Type::Array | Type::List(_) => matches!(v, Value::Array(_)),
        Type::Object | Type::Class(_) | Type::Record(_) => matches!(v, Value::Object(_)),
        _ => true,
    };
    if !valid {
        rt::fail("KRT2200", &format!("expected '{ty}', got '{}'", v.name()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_bindings_reject_incompatible_dynamic_values() {
        let mut session = Session::default();
        session
            .submit("var dynamic: any = 3.5; var valid: num = dynamic;")
            .unwrap();
        assert!(session
            .submit("dynamic = true; var invalid: num = dynamic;")
            .is_err());
    }

    #[test]
    fn nullable_bindings_reject_invalid_dynamic_values() {
        let mut session = Session::default();
        session
            .submit("var dynamic: any = 7; var valid: num? = dynamic;")
            .unwrap();
        assert!(session
            .submit("dynamic = false; var invalid: num? = dynamic;")
            .is_err());
        session.submit("var empty: int? = null;").unwrap();
    }

    #[cfg(feature = "interactive-gui")]
    #[test]
    fn gui_callbacks_belong_to_the_registering_session() {
        let mut first = Session::default();
        first.submit("var hits=0; fn tick():void { hits=hits+1; guiQuit(); } var timer=guiAfter(0,tick);").unwrap();
        Session::default().submit("guiRun();").unwrap();
        assert!(first.globals.get(0) == 0i64.into());
        first.submit("guiRun();").unwrap();
        assert!(first.globals.get(0) == 1i64.into());
    }
    #[test]
    fn submissions_retain_state_without_replaying_previous_effects() {
        let mut s = Session::default();
        s.submit("var hits=0; fn increment():int {hits=hits+1;return hits;}")
            .unwrap();
        s.submit("var first=increment()").unwrap();
        s.submit("var second=increment();").unwrap();
        assert!(s.globals.get(0) == 2i64.into());
        assert!(s.globals.get(1) == 1i64.into());
        assert!(s.globals.get(2) == 2i64.into());
        assert!(s.submit("hits=false;").is_err());
        s.submit("var object={count:hits}").unwrap();
        assert!(rt::member(s.globals.get(3), "count") == 2i64.into());
        assert!(s.submit("error(1);").is_err());
        s.submit("hits=increment();").unwrap();
        assert!(s.globals.get(0) == 3i64.into());
    }
    #[test]
    fn earlier_closures_keep_their_captured_cells() {
        let mut s = Session::default();
        s.submit("fn counter():any {var n=0;fn tick():int {n=n+1;return n;}return tick;}")
            .unwrap();
        s.submit("var f=counter();").unwrap();
        s.submit("var x=f();").unwrap();
        s.submit("x=f();").unwrap();
        assert!(s.globals.get(1) == 2i64.into());
    }
}
