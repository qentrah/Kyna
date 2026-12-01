//! Nested functions retain each referenced outer binding in a shared cell.
use super::lexer::Token;
use super::parser::{always_returns, Parser};
use super::scope::Scope;
use super::{Diagnostic, Expr, Function, Stmt, Type};
use std::collections::HashSet;

impl<'s> Parser<'s> {
    pub(super) fn nested_function(
        &mut self,
        parent: &mut Scope<'s>,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let (name, params, result, _) = self.signature()?;
        let start = self.cursor;
        self.skip_body()?;
        // Include references in descendant functions, so a grandparent binding can
        // be forwarded through the enclosing closure when the descendant escapes.
        let referenced: HashSet<_> = self.body_names(start, self.cursor).collect();
        self.cursor = start;
        let mut visible: Vec<_> = parent
            .visible()
            .into_iter()
            .filter(|(key, _)| {
                referenced.contains(key)
                    && *key != name.text
                    && !params.iter().any(|(p, _)| p.text == *key)
            })
            .collect();
        visible.sort_by_key(|(_, binding)| binding.slot);

        let mut locals = Scope::default();
        for (p, ty) in &params {
            locals.bind(*p, *ty, false)?;
        }
        let mut captures = Vec::new();
        for (key, binding) in visible {
            let inner = locals.bind(Token { text: key, ..name }, binding.ty, binding.mutable)?;
            self.cells.insert(binding.slot);
            captures.push((binding.slot, inner));
        }
        let captured_slots = captures.iter().map(|(_, id)| *id).collect();
        let parent_cells = std::mem::replace(&mut self.cells, captured_slots);
        let enclosing_result = self.result.replace(result);
        let enclosing_closure = self.current_closure.replace(name.text);
        let loops = std::mem::take(&mut self.loops);
        let enclosing_inference = self.inferring.take();
        let body = self.block(&mut locals, true, depth + 1)?;
        self.inferring = enclosing_inference;
        self.loops = loops;
        self.result = enclosing_result;
        self.current_closure = enclosing_closure;
        if result != Type::Void && !always_returns(&body) {
            return Err(name.error("nested function requires a return value on every path"));
        }
        let function = Function {
            name: "<closure>".into(),
            params: params.iter().map(|(_, ty)| *ty).collect(),
            result,
            body,
            cells: std::mem::replace(&mut self.cells, parent_cells),
        };
        let slot = parent.bind(name, Type::Any, false)?;
        Ok(Stmt::Let(slot, Expr::Closure(Box::new(function), captures)))
    }
}
