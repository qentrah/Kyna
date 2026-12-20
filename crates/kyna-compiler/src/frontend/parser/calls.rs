use super::*;
impl<'s> Parser<'s> {
    pub(in crate::frontend) fn coerce(
        &self,
        value: Value,
        expected: Type,
        at: Token<'s>,
    ) -> Result<super::super::Expr, Diagnostic> {
        self.coerce_at_path(value, expected, at, "")
    }

    pub(super) fn coerce_at_path(
        &self,
        mut value: Value,
        expected: Type,
        at: Token<'s>,
        path: &str,
    ) -> Result<super::super::Expr, Diagnostic> {
        if value.ty != expected
            && value
                .literal
                .as_ref()
                .is_some_and(|items| items.fits_array(self, expected))
        {
            return Ok(value.expr);
        }
        let literal = value.literal.take();
        self.coerce_value(value, expected, at, literal.as_ref())
            .map_err(|error| {
                match literal.and_then(|literal| {
                    literal.mismatch(self, expected, &mut path.to_owned(), false)
                }) {
                    Some(detail) => detail.with_code(error.code),
                    None => error,
                }
            })
    }

    pub(super) fn coerce_value(
        &self,
        value: Value,
        expected: Type,
        at: Token<'s>,
        literal: Option<&super::super::literals::Literal>,
    ) -> Result<super::super::Expr, Diagnostic> {
        if value.ty == Type::Any
            && value
                .field_type
                .is_some_and(|ty| !self.contracts.fits(ty, expected) && expected != Type::Null)
        {
            return Err(at.coded("KSEM1505", "incompatible field type"));
        }
        if let Type::Record(expected_id) = expected {
            if let Type::Record(actual) = value.ty {
                if self.record_literal_fits(actual, expected_id, literal) {
                    return Ok(value.expr);
                }
                self.check_record(actual, expected_id, &value.expr)
                    .map_err(|reason| at.coded("KSEM1506", reason))?;
                return Ok(value.expr);
            }
            if let Type::Class(id) = value.ty {
                if self
                    .classes
                    .conforms(id, &self.interfaces.records[expected_id], &self.contracts)
                {
                    return Ok(value.expr);
                }
                return Err(at.coded("KSEM1506", "class does not satisfy interface requirements"));
            }
        }
        if let Type::Class(actual) = value.ty {
            if expected == Type::Object
                || matches!(expected,Type::Class(parent) if self.classes.is_subclass(actual,parent))
            {
                return Ok(value.expr);
            }
        }
        let actual = value.ty;
        self.contracts
            .coerce(value, expected, at)
            .map_err(|mut error| {
                if matches!((actual, expected), (Type::List(_), Type::List(_))) {
                    error.message = format!(
                        "expected {}, found {}",
                        self.describe(expected, &mut 96),
                        self.describe(actual, &mut 96)
                    );
                }
                error
            })
    }

    pub(in crate::frontend) fn function_id(&self, name: &str) -> Option<(usize, usize)> {
        self.signatures
            .get(name)
            .filter(|s| s.generic.is_empty() && s.future.is_none())
            .map(|s| (s.id, s.signature_id))
    }

    pub(in crate::frontend) fn call_builtin(
        &mut self,
        name: Token<'s>,
        args: Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        self.call_builtin_at(name, args, name)
    }

    pub(in crate::frontend) fn call_builtin_at(
        &mut self,
        name: Token<'s>,
        mut args: Vec<Value>,
        at: Token<'s>,
    ) -> Result<Value, Diagnostic> {
        let async_signature: Option<(&str, &[Type], Type)> = match name.text {
            "readFileAsync" => Some(("read_file_async", &[Type::Text], Type::Text)),
            "writeFileAsync" => Some(("write_file_async", &[Type::Text, Type::Text], Type::Bool)),
            "fetchAsync" if args.len() == 1 => {
                Some(("service_fetch_url_async", &[Type::Text], Type::Object))
            }
            "fetchAsync" => Some((
                "service_fetch_async",
                &[Type::Text, Type::Object],
                Type::Object,
            )),
            _ => None,
        };
        if let Some((runtime, params, output)) = async_signature {
            if args.len() != params.len() {
                return Err(name.coded("KSEM1204", "incorrect async argument count"));
            }
            let operands = args
                .into_iter()
                .zip(params)
                .map(|(arg, ty)| self.coerce_argument(arg, *ty))
                .collect::<Result<_, _>>()?;
            let result = self.contracts.future(output);
            return Ok(Value::new(
                super::super::Expr::Builtin(super::super::Builtin { runtime, result }, operands),
                result,
            ));
        }
        if name.text == "delay" {
            let [ms]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "delay expects milliseconds"))?;
            let result = self.contracts.future(Type::Void);
            return Ok(Value::new(
                super::super::Expr::Builtin(
                    super::super::Builtin {
                        runtime: "delay",
                        result,
                    },
                    vec![self.coerce_argument(ms, Type::Int)?],
                ),
                result,
            ));
        }
        if matches!(name.text, "schedule" | "cancel") {
            let [task]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "expected one future"))?;
            if !matches!(task.ty, Type::Future(_)) {
                return Err(name.coded("KSEM1202", "expected a future"));
            }
            let (runtime, result) = if name.text == "schedule" {
                ("schedule", task.ty)
            } else {
                ("cancel", Type::Bool)
            };
            return Ok(Value::new(
                super::super::Expr::Builtin(
                    super::super::Builtin { runtime, result },
                    vec![task.expr],
                ),
                result,
            ));
        }
        if matches!(name.text, "bytesFromArray" | "bytesToArray") {
            let byte = Type::Narrow(super::super::scope::Width::parse("u8").unwrap());
            let list = self.contracts.list(byte);
            if name.text == "bytesFromArray" && args.len() == 1 {
                let value = args.remove(0);
                args.push(Value::new(self.coerce_argument(value, list)?, list));
            }
            let mut result = super::super::builtins::call(name, args, at, |i| self.token_at(i))?;
            if name.text == "bytesToArray" {
                result.ty = list;
            }
            return Ok(result);
        }
        if matches!(name.text, "u64" | "f32" | "i64" | "f64")
            && args
                .iter()
                .any(|v| !v.ty.numeric() && !matches!(v.ty, Type::Any | Type::Num))
        {
            return Err(name.coded("KSEM1202", "expected a number"));
        }
        if let Some(width) = super::super::scope::Width::parse(name.text) {
            let [value]: [Value; 1] = args
                .try_into()
                .map_err(|_| name.coded("KSEM1201", "integer conversion expects one argument"))?;
            let value = if matches!(value.ty, Type::U64 | Type::F32 | Type::Float | Type::Num) {
                Value::new(
                    super::super::Expr::Builtin(
                        super::super::Builtin {
                            runtime: "to_i64",
                            result: Type::Int,
                        },
                        vec![value.boxed()],
                    ),
                    Type::Int,
                )
            } else {
                value
            };
            if !matches!(value.ty, Type::Int | Type::Narrow(_) | Type::Any) {
                return Err(name.coded("KSEM1202", "expected an integer"));
            }
            let ty = Type::Narrow(width);
            return Ok(Value::new(
                super::super::Expr::UnboxValue(ty, Box::new(value.boxed())),
                ty,
            ));
        }
        let value_index = match name.text {
            "push" | "enqueue" | "@array.push" => Some(1),
            "@array.set" => Some(2),
            _ => None,
        };
        if let (Some(index), Some(Type::List(id))) = (value_index, args.first().map(|a| a.ty)) {
            if index < args.len() {
                let value = args.remove(index);
                let element = self.contracts.elements[id];
                let origin = if name.text.starts_with("@array.") && !value.tokens.is_empty() {
                    self.token_at(value.tokens.start)
                } else {
                    at
                };
                args.insert(
                    index,
                    Value::new(self.coerce(value, element, origin)?, element),
                );
            }
        }
        if matches!(
            name.text,
            "map"
                | "filter"
                | "reduce"
                | "sort"
                | "bubbleSort"
                | "find"
                | "any"
                | "all"
                | "pop"
                | "dequeue"
                | "peekQueue"
                | "@array.last"
                | "unique"
        ) && super::super::builtins::signature(name.text, args.len())
            .is_some_and(|(_, params, _)| params.len() == args.len())
        {
            let result = self.collection_result(name, &args)?;
            let mut call = super::super::builtins::call(name, args, at, |i| self.token_at(i))?;
            if call.ty == Type::Any
                && (!result.dynamic() || matches!(result, Type::Num | Type::Optional(_)))
            {
                call.expr = Expr::UnboxValue(result, Box::new(call.expr));
            }
            call.ty = result;
            return Ok(call);
        }
        super::super::builtins::call(name, args, at, |i| self.token_at(i))
    }

    pub(in crate::frontend) fn coerce_argument(
        &self,
        value: Value,
        ty: Type,
    ) -> Result<Expr, Diagnostic> {
        let at = self.token_at(value.tokens.start);
        self.coerce_expression(value, ty, at, "KSEM1202")
    }
    pub(super) fn coerce_expression(
        &self,
        value: Value,
        ty: Type,
        fallback: Token<'s>,
        code: &'static str,
    ) -> Result<Expr, Diagnostic> {
        let range = value.tokens.clone();
        self.coerce(value, ty, fallback).map_err(|mut error| {
            // Keep more precise diagnostics from nested literals.
            if error.start == fallback.offset && !range.is_empty() {
                let first = self.token_at(range.start);
                let last = self.token_at(range.end - 1);
                error.start = first.offset;
                error.line = first.line;
                error.column = first.column;
                error.end = last.offset + last.text.len();
            }
            error.with_code(code)
        })
    }

    pub(in crate::frontend) fn call(
        &mut self,
        name: Token<'s>,
        args: Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        if let Some(sig) = self.signatures.get(name.text) {
            if self
                .inferring
                .as_ref()
                .is_some_and(|(current, _)| *current == name.text)
            {
                return Err(name.coded(
                    "KSEM1503",
                    "recursive function requires an explicit return type",
                ));
            }
            if sig.params.len() != args.len() {
                return Err(name.coded(
                    "KSEM1201",
                    format!(
                        "{} expects {} arguments, got {}",
                        name.text,
                        sig.params.len(),
                        args.len()
                    ),
                ));
            }
            if !sig.generic.is_empty() {
                let mut inferred = HashMap::new();
                for (value, &formal) in args.iter().zip(&sig.params) {
                    self.infer(
                        formal,
                        value.ty,
                        &mut inferred,
                        self.tokens[value.tokens.start],
                    )?;
                }
                if sig.generic.iter().any(|id| !inferred.contains_key(id)) {
                    return Err(name.coded("KSEM1202", "cannot infer generic arguments"));
                }
                let (params, formal_result, id) = (sig.params.clone(), sig.result, sig.id);
                let mut checked = Vec::new();
                for (value, formal) in args.into_iter().zip(params) {
                    let expected = self.substitute(formal, &inferred, name)?;
                    let expr = self.coerce_argument(value, expected)?;
                    checked.push(if matches!(formal, Type::Parameter(_)) {
                        Value::new(expr, expected).boxed()
                    } else {
                        expr
                    });
                }
                let result = self.substitute(formal_result, &inferred, name)?;
                let call = super::super::Expr::Call(id, checked);
                let expr = if matches!(formal_result, Type::Parameter(_)) && !result.dynamic() {
                    super::super::Expr::UnboxValue(result, Box::new(call))
                } else {
                    call
                };
                return Ok(Value::new(expr, result));
            }
            if let Some(future) = sig.future {
                let arguments = args
                    .into_iter()
                    .zip(&sig.params)
                    .map(|(arg, &ty)| Ok(Value::new(self.coerce_argument(arg, ty)?, ty).boxed()))
                    .collect::<Result<Vec<_>, Diagnostic>>()?;
                return Ok(Value::new(
                    super::super::Expr::Defer(
                        Box::new(super::super::Expr::Function(sig.id)),
                        arguments,
                    ),
                    future,
                ));
            }
            let args = args
                .into_iter()
                .zip(&sig.params)
                .map(|(v, ty)| self.coerce_expression(v, *ty, name, "KSEM1202"))
                .collect::<Result<_, _>>()?;
            let expr = super::super::Expr::Call(sig.id, args);
            let expr = if sig.result != sig.checked_result && !sig.checked_result.dynamic() {
                super::super::Expr::UnboxValue(sig.checked_result, Box::new(expr))
            } else {
                expr
            };
            Ok(Value::new(expr, sig.checked_result))
        } else {
            self.call_builtin(name, args)
        }
    }
}
