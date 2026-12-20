use super::lexer::Token;
use super::parser::Parser;
use super::scope::Scope;
use super::{Diagnostic, Stmt, Type};

impl<'s> Parser<'s> {
    pub(super) fn loop_statement(
        &mut self,
        scope: &mut Scope<'s>,
        in_function: bool,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let label = if self.next_text() == ":" {
            let name = self.identifier()?;
            self.expect(":")?;
            if self
                .loops
                .iter()
                .any(|(label, _, _)| *label == Some(name.text))
            {
                return Err(name.coded("KSEM1303", "loop label already active"));
            }
            Some(name.text)
        } else {
            None
        };
        let while_loop = self.take("while");
        let plain_loop = !while_loop && !self.take("for");
        if plain_loop {
            self.expect("loop")?;
        }
        let id = self.next_loop;
        self.next_loop += 1;
        self.loops.push((label, id, true));
        if plain_loop && self.peek().text == "{" {
            let body = self.block(scope, in_function, depth + 1)?;
            self.loops.pop();
            return Ok(Stmt::Loop {
                id,
                condition: None,
                step: None,
                body,
            });
        }
        self.expect("(")?;
        scope.enter();
        let mut init = Vec::new();
        if !while_loop && !self.take(";") {
            init.push(
                if matches!(self.peek().text, "var" | "let" | "const" | "set") {
                    self.declaration(scope, in_function, depth + 1)?
                } else if matches!(self.next_text(), "=" | ":") {
                    self.binding_assignment(scope, false)?
                } else {
                    self.loop_clause(scope)?
                },
            );
            self.expect(";")?;
        }
        let condition = if !while_loop && self.peek().text == ";" {
            None
        } else {
            let token = self.peek();
            Some(
                self.statement_expression(scope)?
                    .require(Type::Bool, token)
                    .map_err(|e| e.with_code("KSEM1304"))?,
            )
        };
        let step = if while_loop {
            None
        } else {
            self.expect(";")?;
            if self.peek().text == ")" {
                None
            } else {
                Some(Box::new(self.loop_clause(scope)?))
            }
        };
        self.expect(")")?;
        let body = self.block(scope, in_function, depth + 1)?;
        scope.leave();
        self.loops.pop();
        init.push(Stmt::Loop {
            id,
            condition,
            step,
            body,
        });
        Ok(Stmt::Block(init))
    }

    fn loop_clause(&mut self, scope: &mut Scope<'s>) -> Result<Stmt, Diagnostic> {
        if self.next_text() == "=" {
            self.assignment(scope)
        } else {
            Ok(Stmt::Eval(self.statement_expression(scope)?.expr))
        }
    }

    pub(super) fn loop_jump(&mut self) -> Result<Stmt, Diagnostic> {
        let token: Token<'s> = self.peek();
        self.cursor += 1;
        let label = if self.peek().text == ";" {
            None
        } else {
            Some(self.identifier()?.text)
        };
        let id = self
            .loops
            .iter()
            .rev()
            .find(|(name, _, is_loop)| {
                (token.text == "break" || *is_loop) && (label.is_none() || *name == label)
            })
            .map(|(_, id, _)| *id)
            .ok_or_else(|| {
                token.coded(
                    if label.is_some() {
                        "KSEM1302"
                    } else {
                        "KSEM1301"
                    },
                    "no matching enclosing loop",
                )
            })?;
        self.expect(";")?;
        Ok(if token.text == "break" {
            Stmt::Break(id)
        } else {
            Stmt::Continue(id)
        })
    }
}
