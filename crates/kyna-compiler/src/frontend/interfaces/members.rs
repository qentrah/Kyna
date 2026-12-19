//! Compose contracts without silently changing an inherited member type.
use super::{Diagnostic, Record, Token, Type};

fn conflict(at: Token<'_>, name: &str) -> Diagnostic {
    at.coded("KSEM1509", format!("conflicting interface member '{name}'"))
}

impl Record {
    pub(super) fn add_field(
        &mut self,
        name: &str,
        mut field: (Type, bool),
        at: Token<'_>,
    ) -> Result<(), Diagnostic> {
        if self.methods.contains_key(name) {
            return Err(conflict(at, name));
        }
        if let Some(&(ty, optional)) = self.fields.get(name) {
            if ty != field.0 {
                return Err(conflict(at, name));
            }
            // A field required by either parent remains mandatory.
            field.1 &= optional;
        }
        self.fields.insert(name.to_owned(), field);
        Ok(())
    }

    pub(super) fn add_method(
        &mut self,
        name: &str,
        sig: usize,
        at: Token<'_>,
    ) -> Result<(), Diagnostic> {
        if self.fields.contains_key(name) || self.methods.get(name).is_some_and(|&old| old != sig) {
            return Err(conflict(at, name));
        }
        self.methods.insert(name.to_owned(), sig);
        Ok(())
    }

    pub(super) fn inherit(&mut self, base: &Self, at: Token<'_>) -> Result<(), Diagnostic> {
        for (name, &field) in &base.fields {
            self.add_field(name, field, at)?;
        }
        for (name, &sig) in &base.methods {
            self.add_method(name, sig, at)?;
        }
        for &sig in &base.calls {
            if !self.calls.contains(&sig) {
                self.calls.push(sig);
            }
        }
        for &index in &base.indexes {
            if self.indexes.iter().any(|&other| other != index) {
                return Err(conflict(at, "index signature"));
            }
            if !self.indexes.contains(&index) {
                self.indexes.push(index);
            }
        }
        Ok(())
    }
}
