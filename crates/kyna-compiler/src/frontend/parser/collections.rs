//! Element and callback contracts for array operations.
use super::{Diagnostic, Parser, Token, Type, Value};

impl<'s> Parser<'s> {
    pub(super) fn collection_result(
        &mut self,
        name: Token<'s>,
        args: &[Value],
    ) -> Result<Type, Diagnostic> {
        let array = args[0].ty;
        let element = match array {
            Type::List(id) => self.contracts.elements[id],
            Type::Array | Type::Any => Type::Any,
            _ => return Err(name.coded("KSEM1205", format!("expected array, found {array}"))),
        };
        let array_result = if array == Type::Any {
            Type::Array
        } else {
            array
        };
        // An empty read can return null. Only narrow types with a supported
        // nullable representation; leave dynamic and compound values boxed.
        let output = match name.text {
            "find" | "pop" | "peekQueue" | "dequeue" | "@array.last" => match element {
                Type::Optional(_) => element,
                _ if element.scalar().is_some() => self.contracts.nullable(element),
                _ => Type::Any,
            },
            "any" | "all" => Type::Bool,
            _ => array_result,
        };
        let Some(callback) = args.get(1) else {
            return Ok(output);
        };
        let (parameters, indexed, expected_result, fallback): (&[Type], _, _, _) = match name.text {
            "map" => (&[element, Type::Int], true, None, Type::Array),
            "filter" | "find" | "any" | "all" => {
                (&[element, Type::Int], true, Some(Type::Bool), output)
            }
            "reduce" => (
                &[args[2].ty, element, Type::Int],
                true,
                Some(args[2].ty),
                args[2].ty,
            ),
            _ => (&[element, element], false, None, array_result),
        };
        let at = self.tokens[callback.tokens.start];
        let invalid = |message| at.coded("KSEM1205", format!("{} callback {message}", name.text));
        let (actual, result) = match callback.ty {
            Type::Any | Type::Func(usize::MAX) => return Ok(fallback),
            Type::Func(id) => &self.contracts.signatures[id],
            _ => return Err(invalid("must be callable".to_owned())),
        };
        let required = parameters.len() - usize::from(indexed);
        if !(required..=parameters.len()).contains(&actual.len()) {
            let count = if indexed {
                format!("{required} or {}", parameters.len())
            } else {
                required.to_string()
            };
            return Err(invalid(format!("must accept {count} arguments")));
        }
        for (index, (&supplied, &parameter)) in parameters.iter().zip(actual).enumerate() {
            if !self.callback_type_fits(supplied, parameter) {
                let supplied = self.literal_type_name(supplied);
                let parameter = self.literal_type_name(parameter);
                return Err(invalid(format!(
                    "argument {} receives {supplied}, but the parameter expects {parameter}",
                    index + 1
                )));
            }
        }
        if matches!(name.text, "map" | "reduce") && *result == Type::Void {
            return Err(invalid("must return a value, found void".to_owned()));
        }
        if let Some(expected) = expected_result {
            if !self.callback_type_fits(*result, expected) {
                let result = self.literal_type_name(*result);
                let expected = self.literal_type_name(expected);
                return Err(invalid(format!("must return {expected}, found {result}")));
            }
        }
        Ok(if name.text == "map" {
            self.contracts.list(*result)
        } else {
            fallback
        })
    }

    fn callback_type_fits(&self, actual: Type, expected: Type) -> bool {
        match (actual, expected) {
            (Type::Union(id), _) => self.contracts.unions[id]
                .iter()
                .all(|&ty| self.callback_type_fits(ty, expected)),
            (_, Type::Union(id)) => self.contracts.unions[id]
                .iter()
                .any(|&ty| self.callback_type_fits(actual, ty)),
            (Type::Record(actual), Type::Record(expected)) => self.record_fits(actual, expected),
            (Type::Class(actual), Type::Record(expected)) => {
                self.classes
                    .conforms(actual, &self.interfaces.records[expected], &self.contracts)
            }
            (Type::Class(actual), Type::Class(expected)) => {
                self.classes.is_subclass(actual, expected)
            }
            (Type::Class(_) | Type::Record(_), Type::Object) => true,
            _ => self.contracts.fits(actual, expected),
        }
    }
}
