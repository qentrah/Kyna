//! Evaluate checked Kyna operations against the persistent state of a REPL session.
mod builtins;
mod expression;
use crate::frontend::{self, Expr, Function, Program, Stmt, Type};
use kyna_runtime::{self as rt, Capture, Flow, Globals, Null, Value};
use std::{collections::HashMap, rc::Rc};
type Locals = HashMap<usize, Capture<Value>>;
type Eval<T> = Result<T, Flow>;

#[derive(Default)]
pub struct Session {
    source: String,
    globals: Globals,
}
impl Session {
    pub fn submit(&mut self, input: &str) -> Result<(), String> {
        let offset = self.source.len();
        let source = format!("{}{input}\n", self.source);
        let program = Rc::new(frontend::parse(&source).map_err(|mut d| {
            d.line = d.line.saturating_sub(self.source.lines().count());
            d.to_string()
        })?);
        let start = program.body_offsets.partition_point(|at| *at < offset);
        let mut frame = Frame::new(program.clone(), &self.globals, 0);
        self.source = source;
        match guarded(|| frame.statements(&program.body[start..])) {
            Flow::Next => Ok(()),
            Flow::Throw(error) => Err(format!(
                "{}: {}",
                rt::member(error.clone(), "code"),
                rt::member(error, "message")
            )),
            _ => unreachable!("the checker forbids top-level transfers"),
        }
    }
}
fn guarded(body: impl FnOnce() -> Eval<()>) -> Flow {
    rt::guard(|| body().err().unwrap_or(Flow::Next))
}

struct Frame<'g> {
    program: Rc<Program>,
    globals: &'g Globals,
    depth: usize,
    locals: Locals,
    this: Value,
}
impl<'g> Frame<'g> {
    fn new(program: Rc<Program>, globals: &'g Globals, depth: usize) -> Self {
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
        rt::closure(p.functions[i].params.len(), vec![], move |_, g, d, args| {
            let mut frame = Frame::new(p.clone(), g, d);
            frame.call(&p.functions[i], args)
        })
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
            Stmt::SetIndex(x, i, v) => rt::set_index(self.expr(x)?, self.expr(i)?, self.expr(v)?),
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
fn checked(ty: Type, v: Value) -> Value {
    let valid = match ty {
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
