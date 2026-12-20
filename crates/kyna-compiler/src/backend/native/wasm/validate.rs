// Validate the resolved operations, including closures and uncalled functions.
// Only pure builtins are portable. New host libraries must opt in explicitly.
use super::WasmError;
use crate::frontend::{Expr, Program, Stmt};

pub(super) fn check(program: &Program) -> Result<(), WasmError> {
    let mut pass = Check {
        program,
        site: None,
    };
    pass.block(&program.body)?;
    for f in &program.functions {
        pass.site = None;
        pass.block(&f.body)?;
    }
    Ok(())
}

struct Check<'a> {
    program: &'a Program,
    site: Option<usize>,
}

impl Check<'_> {
    fn reject(&self, operation: &str) -> WasmError {
        WasmError::at(
            self.site.map(|i| &self.program.sites[i]),
            "KWASM1002",
            format!("'{operation}' is unavailable in a standalone WebAssembly library"),
        )
    }

    fn block(&mut self, stmts: &[Stmt]) -> Result<(), WasmError> {
        for stmt in stmts {
            use Stmt::*;
            match stmt {
                Site(id) => self.site = Some(*id),
                Print(_) => return Err(self.reject("print")),
                Try {
                    body,
                    catch,
                    finally,
                } => {
                    self.block(body)?;
                    if let Some((_, block)) = catch {
                        self.block(block)?;
                    }
                    self.block(finally)?;
                }
                Throw(v) => self.expr(v)?,
                Let(_, v)
                | DefineGlobal(_, v)
                | AssignGlobal(_, v)
                | Assign(_, v)
                | Return(v)
                | Eval(v) => self.expr(v)?,
                LetScalarArray(_, _, values) => self.list(values)?,
                Block(body) => self.block(body)?,
                If(cond, yes, no) => {
                    self.expr(cond)?;
                    self.block(yes)?;
                    self.block(no)?;
                }
                Loop {
                    condition,
                    step,
                    body,
                    ..
                } => {
                    if let Some(cond) = condition {
                        self.expr(cond)?;
                    }
                    if let Some(update) = step {
                        self.block(std::slice::from_ref(update.as_ref()))?;
                    }
                    self.block(body)?;
                }
                SetIndex(a, i, v, ..) => {
                    self.expr(a)?;
                    self.expr(i)?;
                    self.expr(v)?;
                }
                SetMember(a, _, v) => {
                    self.expr(a)?;
                    self.expr(v)?;
                }
                ReturnVoid | Break(_) | Continue(_) => {}
            }
        }
        Ok(())
    }

    fn list(&mut self, values: &[Expr]) -> Result<(), WasmError> {
        for v in values {
            self.expr(v)?;
        }
        Ok(())
    }

    fn expr(&mut self, expr: &Expr) -> Result<(), WasmError> {
        use Expr::*;
        let saved = self.site;
        match expr {
            At(id, v) => {
                self.site = Some(*id);
                self.expr(v)?;
            }
            ArgInt(_) => return Err(self.reject("argInt")),
            Builtin(b, args) => {
                match b.runtime {
                    name if ["gui_", "service_", "geometry_", "ml_"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix)) => {}
                    "schedule"
                    | "delay"
                    | "run_next"
                    | "run_tasks"
                    | "cancel"
                    | "yield_task"
                    | "read_file_async"
                    | "write_file_async"
                    | "utf8_encode"
                    | "utf8_decode"
                    | "bytes_from_array"
                    | "bytes_to_array"
                    | "to_u64"
                    | "to_i64"
                    | "to_f32"
                    | "to_f64"
                    | "negate_single"
                    | "value_len"
                    | "type_of"
                    | "int_div"
                    | "float_sqrt"
                    | "float_sin"
                    | "float_atan2"
                    | "float_exp"
                    | "float_acos"
                    | "float_floor"
                    | "float_abs"
                    | "float_max"
                    | "int_abs"
                    | "int_max"
                    | "float_cos"
                    | "float_clamp"
                    | "int_clamp"
                    | "to_string"
                    | "text_from_code_point"
                    | "text_code_point_at"
                    | "text_contains"
                    | "text_find"
                    | "text_slice"
                    | "text_tail"
                    | "text_trim"
                    | "text_lower"
                    | "text_upper"
                    | "text_replace"
                    | "text_split"
                    | "gc_stats"
                    | "collect_garbage"
                    | "push"
                    | "pop"
                    | "keys"
                    | "unique"
                    | "sorted"
                    | "sort_with"
                    | "create_queue"
                    | "dequeue"
                    | "peek_queue"
                    | "queue_is_empty"
                    | "apply"
                    | "user_error" => (),
                    "array_all" | "array_any" | "array_clear" | "array_concat"
                    | "array_contains" | "array_copy" | "array_filter" | "array_find"
                    | "array_get" | "array_index" | "array_join" | "array_join_plain"
                    | "array_last" | "array_map" | "array_push" | "array_reduce"
                    | "array_reverse" | "array_set" | "array_slice" | "array_tail" => (),
                    name => return Err(self.reject(name)),
                }
                self.list(args)?;
            }
            Block(stmts, v) => {
                self.block(stmts)?;
                self.expr(v)?;
            }
            Closure(f, _) => self.block(&f.body)?,
            Member(v, _)
            | OptionalMember(v, _)
            | BoxValue(v)
            | CheckUnion(_, v)
            | UnboxValue(_, v)
            | Not(v)
            | ToFloat(v) => self.expr(v)?,
            Array(values) | Call(_, values) => self.list(values)?,
            Defer(f, args) | Invoke(f, args) => {
                self.expr(f)?;
                self.list(args)?;
            }
            Object(fields) | Instance(_, fields, _) => {
                for (_, v) in fields {
                    self.expr(v)?;
                }
            }
            If(cond, yes, no) => {
                self.expr(cond)?;
                self.expr(yes)?;
                self.expr(no)?;
            }
            Index(a, b, _)
            | DynamicBinary(_, a, b)
            | Compare(_, a, b, _)
            | Add(a, b)
            | Sub(a, b)
            | Mul(a, b)
            | Div(a, b)
            | Rem(a, b)
            | FloatAdd(a, b)
            | FloatSub(a, b)
            | FloatMul(a, b)
            | Concat(a, b)
            | And(a, b)
            | Or(a, b) => {
                self.expr(a)?;
                self.expr(b)?;
            }
            Uint(_) | Int(_) | Char(_) | Global(_) | Float(_) | Null | Function(_)
            | SelfClosure | Bool(_) | Text(_) | Local(_) => {}
        }
        self.site = saved;
        Ok(())
    }
}
