use super::expressions::Value;
use super::lexer::Token;
use super::parser::Parser;
use super::scope::Scope;
use super::{Diagnostic, Expr, Stmt, Type};
use std::collections::HashSet;

#[derive(Hash, PartialEq, Eq)]
enum CaseKey {
    Int(i64),
    Float(u64),
    Text(String),
    Char(char),
    Bool(bool),
    Null,
}
impl CaseKey {
    fn float(value: f64) -> Self {
        if value.fract() == 0.0 && (-9223372036854775808.0..9223372036854775808.0).contains(&value)
        {
            Self::Int(value as i64)
        } else {
            Self::Float(value.to_bits())
        }
    }
    fn literal(expr: &Expr) -> Option<Self> {
        Some(match expr {
            Expr::Int(i) => Self::Int(*i),
            Expr::Float(f) => Self::float(*f),
            Expr::Text(s) => Self::Text(s.clone()),
            Expr::Char(c) => Self::Char(*c),
            Expr::Bool(b) => Self::Bool(*b),
            Expr::Null => Self::Null,
            Expr::Sub(a, b) => match (&**a, &**b) {
                (Expr::Int(0), Expr::Int(i)) => Self::Int(i.checked_neg()?),
                _ => return None,
            },
            Expr::FloatMul(a, b) => match (&**a, &**b) {
                (Expr::Float(n), Expr::Float(f)) if *n == -1.0 => Self::float(-f),
                _ => return None,
            },
            _ => return None,
        })
    }
}

impl<'s> Parser<'s> {
    pub(super) fn value_block(&mut self, scope: &mut Scope<'s>) -> Result<Value, Diagnostic> {
        self.expect("{")?;
        scope.enter();
        let mut stmts = Vec::new();
        loop {
            let start = self.peek();
            if matches!(start.text, "}" | "") {
                return Err(start.error("value block requires a final expression"));
            }
            if matches!(
                start.text,
                "var"
                    | "let"
                    | "const"
                    | "set"
                    | "while"
                    | "loop"
                    | "switch"
                    | "try"
                    | "throw"
                    | "return"
                    | "break"
                    | "continue"
                    | "fn"
                    | "func"
                    | "print"
            ) || start.kind == "loop"
                || matches!(self.next_text(), "=" | ":")
            {
                stmts.push(self.statement(scope, self.result.is_some(), self.operand_depth)?);
                continue;
            }
            let value = self.expression(scope, 0)?;
            if self.take(";") {
                stmts.push(Stmt::Eval(value.expr));
                continue;
            }
            self.expect("}")?;
            scope.leave();
            let expr = if stmts.is_empty() {
                value.expr
            } else {
                Expr::Block(stmts, Box::new(value.expr))
            };
            return Ok(Value::new(expr, value.ty));
        }
    }

    pub(super) fn match_value(&mut self, scope: &mut Scope<'s>) -> Result<Value, Diagnostic> {
        let start = self.peek();
        self.expect("(")?;
        let subject = self.expression(scope, 0)?;
        self.expect(")")?;
        self.expect("{")?;
        if let Type::Enum(id) = subject.ty {
            return self.match_enum(scope, subject, id, start);
        }
        let slot = self.temp();
        let mut arms = Vec::new();
        let mut default = None;
        let mut patterns = HashSet::new();
        let mut booleans = [false, false];
        let mut exhaustive_arm = None;
        let mut results = Vec::new();
        while !self.take("}") {
            let at = self.peek();
            if default.is_some() {
                return Err(at.coded("KSEM1402", "match arm follows the wildcard"));
            }
            let condition = if self.take("_") {
                if exhaustive_arm.is_some() {
                    return Err(at.coded(
                        "KSEM1402",
                        "match wildcard is unreachable after both boolean literals",
                    ));
                }
                None
            } else {
                let mark = self.cursor;
                let pattern = self.expression(scope, 0)?;
                if !self.contracts.fits(pattern.ty, subject.ty)
                    && !(pattern.ty.numeric() && subject.ty.numeric())
                {
                    return Err(at.coded("KSEM1404", "match pattern does not fit the subject type"));
                }
                if let Some(key) = CaseKey::literal(&pattern.expr).filter(|_| {
                    self.cursor - mark == 1 || self.cursor - mark == 2 && at.text == "-"
                }) {
                    if !patterns.insert(key) {
                        let last = self.previous();
                        let mut diagnostic =
                            at.coded("KSEM1403", "duplicate literal match pattern");
                        diagnostic.end = last.offset + last.text.len();
                        return Err(diagnostic);
                    }
                    if let Expr::Bool(value) = &pattern.expr {
                        booleans[usize::from(*value)] = true;
                        if subject.ty == Type::Bool && booleans == [true, true] {
                            exhaustive_arm = Some(arms.len());
                        }
                    }
                }
                Some(
                    Value::new(Expr::Local(slot), subject.ty)
                        .binary(
                            Token {
                                text: "==",
                                ..start
                            },
                            pattern,
                        )?
                        .expr,
                )
            };
            self.expect("=>")?;
            let result = self.expression(scope, 0)?;
            self.expect(";")?;
            results.push(result.ty);
            if let Some(cond) = condition {
                arms.push((cond, result));
            } else {
                default = Some(result);
            }
        }
        if let Some(last) = exhaustive_arm {
            let (_, fallback) = arms.remove(last);
            // All subsequent patterns are unreachable once both literals occur.
            arms.truncate(last);
            default = Some(fallback);
        }
        let otherwise = default.ok_or_else(|| {
            start.coded("KSEM1401", "match expression does not cover every value")
        })?;
        let ty = self.contracts.merge(results);
        let mut result = Value::new(self.coerce(otherwise, ty, start)?, ty);
        for (cond, arm) in arms.into_iter().rev() {
            result.expr = Expr::If(
                Box::new(cond),
                Box::new(self.coerce(arm, ty, start)?),
                Box::new(result.expr),
            );
        }
        result.expr = Expr::Block(vec![Stmt::Let(slot, subject.expr)], Box::new(result.expr));
        Ok(result)
    }

    pub(super) fn switch(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let start = self.peek();
        self.expect("(")?;
        let subject = self.statement_expression(scope)?;
        self.expect(")")?;
        self.expect("{")?;
        let slot = self.temp();
        let id = self.next_loop;
        self.next_loop += 1;
        self.loops.push((None, id, false));
        let mut keys = HashSet::new();
        let mut cases = Vec::new();
        let mut default = None;
        while !self.take("}") {
            if default.is_some() {
                return Err(self.peek().coded(
                    if self.peek().text == "default" {
                        "KSYN1301"
                    } else {
                        "KSYN1302"
                    },
                    "default must be the last switch arm",
                ));
            }
            if self.take("default") {
                self.expect(":")?;
                default = Some(self.block(scope, in_function, depth + 1)?);
            } else {
                self.expect("case")?;
                let at = self.peek();
                let index = self.cursor;
                let test = self.statement_expression(scope)?;
                let key = CaseKey::literal(&test.expr)
                    .filter(|_| {
                        self.cursor - index == 1 || self.cursor - index == 2 && at.text == "-"
                    })
                    .ok_or_else(|| at.coded("KSEM1305", "switch case requires a literal"))?;
                if !keys.insert(key) {
                    return Err(at.coded("KSEM1306", "duplicate switch case"));
                }
                if subject.ty != Type::Any
                    && !(subject.ty.numeric() && test.ty.numeric())
                    && !self.contracts.fits(test.ty, subject.ty)
                {
                    return Err(at.coded("KSEM1307", "case type incompatible with switch subject"));
                }
                let condition = Value::new(Expr::Local(slot), subject.ty)
                    .binary(
                        Token {
                            text: "==",
                            ..start
                        },
                        test,
                    )?
                    .expr;
                self.expect(":")?;
                cases.push((condition, self.block(scope, in_function, depth + 1)?));
            }
        }
        self.loops.pop();
        if default.is_none() && cases.is_empty() {
            return Err(start.error("empty switch"));
        }
        let mut chain = default.unwrap_or_default();
        for (test, then) in cases.into_iter().rev() {
            chain = vec![Stmt::If(test, then, chain)];
        }
        chain.push(Stmt::Break(id));
        Ok(Stmt::Block(vec![
            Stmt::Let(slot, subject.expr),
            Stmt::Loop {
                id,
                condition: None,
                step: None,
                body: chain,
            },
        ]))
    }
}
