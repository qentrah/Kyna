//! A direct immutable decode with a literal descriptor can be refined inside
//! its success branch. Runtime descriptors keep the dynamic object protocol.
use super::{interfaces::Record, parser::Parser, Expr, Type};

fn literal(mut expr: &Expr) -> &Expr {
    while let Expr::At(_, inner) | Expr::BoxValue(inner) = expr {
        expr = inner;
    }
    expr
}

fn field<'a>(fields: &'a [(String, Expr)], key: &str) -> Option<&'a Expr> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| literal(v))
}

fn flag(fields: &[(String, Expr)], key: &str) -> Option<bool> {
    match field(fields, key) {
        None => Some(false),
        Some(Expr::Bool(value)) => Some(*value),
        _ => None,
    }
}

impl Parser<'_> {
    pub(super) fn decode_success(&mut self, expr: &Expr) -> Option<Type> {
        let Expr::Builtin(builtin, args) = literal(expr) else {
            return None;
        };
        if builtin.runtime != "service_json_decode" {
            return None;
        }
        let (ty, false) = self.json_shape(args.get(1)?)? else {
            return None;
        };
        let mut success = Record::default();
        success.fields.insert("ok".into(), (Type::Bool, false));
        success.fields.insert("value".into(), (ty, false));
        success.fields.insert("error".into(), (Type::Any, false));
        Some(self.interfaces.literal(success))
    }

    fn json_shape(&mut self, expr: &Expr) -> Option<(Type, bool)> {
        let Expr::Object(fields) = literal(expr) else {
            return None;
        };
        let Expr::Text(kind) = field(fields, "type")? else {
            return None;
        };
        let mut ty = match kind.as_str() {
            "str" => Type::Text,
            "int" => Type::Int,
            "float" => Type::Float,
            "bool" => Type::Bool,
            "array" => {
                let (item, false) = self.json_shape(field(fields, "items")?)? else {
                    return None;
                };
                self.contracts.list(item)
            }
            "object" => {
                let Expr::Object(entries) = field(fields, "fields")? else {
                    return None;
                };
                let mut record = Record::default();
                for (name, shape) in entries {
                    record.fields.insert(name.clone(), self.json_shape(shape)?);
                }
                self.interfaces.literal(record)
            }
            _ => return None,
        };
        if flag(fields, "nullable")? {
            ty = self.contracts.nullable(ty);
        }
        Some((ty, flag(fields, "optional")?))
    }
}
