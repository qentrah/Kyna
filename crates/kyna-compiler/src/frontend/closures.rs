//! Nested functions retain each referenced outer binding in a shared cell.
use super::flow::can_fall_through;
use super::lexer::Token;
use super::parser::Parser;
use super::scope::Scope;
use super::{Diagnostic, Expr, Function, Stmt, Type};
use std::collections::HashSet;

impl<'s> Parser<'s> {
    /// Publish callable slots before resolving sibling function bodies. Creating
    /// the closure can be hoisted once every captured local exists.
    pub(super) fn predeclare_functions(
        &mut self,
        scope: &mut Scope<'s>,
    ) -> Result<Vec<Stmt>, Diagnostic> {
        let start = self.cursor;
        let mut declarations = Vec::new();
        let mut nesting = 0;
        while !self.peek().text.is_empty() {
            match self.peek().text {
                "}" if nesting == 0 => break,
                "}" => nesting -= 1,
                "{" => nesting += 1,
                "fn" | "func"
                    if nesting == 0 && self.next_text() != "(" && self.next_text() != ";" =>
                {
                    let cursor = self.cursor;
                    self.cursor += 1;
                    // A generic callable type annotation can also spell 'func'.
                    if self
                        .peek()
                        .text
                        .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                        && self.next_text() == "("
                    {
                        let (name, params, result, _) = self.signature()?;
                        let sig = self
                            .contracts
                            .signature(params.into_iter().map(|(_, ty)| ty).collect(), result);
                        self.declare_type(name, Type::Func(sig), "function");
                        let slot = scope.bind(name, Type::Func(sig), false)?;
                        declarations.push(Stmt::Let(slot, Expr::BoxValue(Box::new(Expr::Null))));
                        self.skip_body()?;
                        continue;
                    }
                    self.cursor = cursor;
                }
                _ => {}
            }
            self.cursor += 1;
        }
        self.cursor = start;
        Ok(declarations)
    }

    pub(super) fn nested_function(
        &mut self,
        parent: &mut Scope<'s>,
        depth: usize,
    ) -> Result<Stmt, Diagnostic> {
        let (name, params, result, _) = self.signature()?;
        let closure = self.closure_body(parent, name, &params, result, depth)?;
        if let Some(binding) = parent.lookup(name.text) {
            return Ok(Stmt::Assign(binding.slot, closure));
        }
        // Expression blocks resolve statements without predeclaring their tails.
        let sig = self
            .contracts
            .signature(params.iter().map(|(_, t)| *t).collect(), result);
        self.declare_type(name, Type::Func(sig), "function");
        let slot = parent.bind(name, Type::Func(sig), false)?;
        Ok(Stmt::Let(slot, closure))
    }

    pub(super) fn closure_body(
        &mut self,
        parent: &mut Scope<'s>,
        name: Token<'s>,
        params: &[(Token<'s>, Type)],
        result: Type,
        depth: usize,
    ) -> Result<Expr, Diagnostic> {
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
        for (p, ty) in params {
            self.declare_type(*p, *ty, "parameter");
            locals.bind(*p, *ty, false)?;
        }
        let mut captures = Vec::new();
        for (key, binding) in visible {
            let inner = locals.insert(Token { text: key, ..name }, binding)?;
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
        parent.capture_writes(&locals, &captures);
        self.inferring = enclosing_inference;
        self.loops = loops;
        self.result = enclosing_result;
        self.current_closure = enclosing_closure;
        if result != Type::Void && can_fall_through(&body) {
            return Err(name.error("nested function requires a return value on every path"));
        }
        let function = Function {
            name: name.text.into(),
            params: params.iter().map(|(_, ty)| *ty).collect(),
            result,
            body,
            cells: std::mem::replace(&mut self.cells, parent_cells),
        };
        Ok(Expr::Closure(Box::new(function), captures))
    }
}
