use super::expressions::Value;
use super::lexer::Token;
use super::parser::Parser;
use super::scope::Scope;
use super::{Diagnostic, Expr, Stmt};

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
            ) || self.next_text() == "="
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
        let slot = self.temp();
        let mut arms = Vec::new();
        let mut default = None;
        while !self.take("}") {
            if default.is_some() {
                return Err(self.peek().error("wildcard must be the last match arm"));
            }
            let condition = if self.take("_") {
                None
            } else {
                let pattern = self.expression(scope, 0)?;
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
            if let Some(cond) = condition {
                arms.push((cond, result));
            } else {
                default = Some(result);
            }
        }
        let mut result = default.ok_or_else(|| {
            start.coded(
                "KSEM1401",
                "native match expression requires a wildcard arm",
            )
        })?;
        for (cond, arm) in arms.into_iter().rev() {
            let yes = arm.require(result.ty, start)?;
            result.expr = Expr::If(Box::new(cond), Box::new(yes), Box::new(result.expr));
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
        let mut cases = Vec::new();
        let mut default = None;
        while !self.take("}") {
            if default.is_some() {
                return Err(self.peek().error("default must be the last switch arm"));
            }
            if self.take("default") {
                self.expect(":")?;
                default = Some(self.block(scope, in_function, depth + 1)?);
            } else {
                self.expect("case")?;
                let test = self.statement_expression(scope)?;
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
