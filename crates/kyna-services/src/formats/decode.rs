use super::{json, Data};
use std::collections::BTreeMap;

pub fn json_decode(source: &str, descriptor: &Data) -> Data {
    match decode(source, descriptor) {
        Ok(value) => json!({ "ok": true, "value": value, "error": null }),
        Err(error) => json!({ "ok": false, "value": null, "error": error }),
    }
}

fn decode(source: &str, descriptor: &Data) -> Result<Data, Data> {
    let shape = Shape::read(descriptor, "$", false)?;
    let value = serde_json::from_str(source).map_err(|error| {
        json!({
            "kind": "malformed_json",
            "operation": "json.decode",
            "line": error.line(),
            "column": error.column(),
            "message": error.to_string(),
        })
    })?;
    shape.validate(Some(&value), "$")?;
    Ok(value)
}

struct Shape<'a> {
    children: Children<'a>,
    expected: &'a str,
    optional: bool,
    nullable: bool,
}

enum Children<'a> {
    None,
    Fields(BTreeMap<&'a str, Shape<'a>>),
    Items(Box<Shape<'a>>),
}

impl<'a> Shape<'a> {
    fn read(descriptor: &'a Data, path: &str, field: bool) -> Result<Self, Data> {
        let invalid = |message: &str| {
            json!({
                "kind": "invalid_shape",
                "operation": "json.decode",
                "path": path,
                "message": message,
            })
        };
        let fields = descriptor
            .as_object()
            .ok_or_else(|| invalid("expected a shape descriptor object"))?;
        let expected = fields
            .get("type")
            .and_then(Data::as_str)
            .ok_or_else(|| invalid("shape requires a string type"))?;
        let flag = |key| {
            fields
                .get(key)
                .map(|value| {
                    value
                        .as_bool()
                        .ok_or_else(|| invalid(&format!("shape flag '{key}' must be bool")))
                })
                .transpose()
                .map(|value| value.unwrap_or(false))
        };
        for key in fields.keys() {
            let allowed = match key.as_str() {
                "type" | "nullable" => true,
                "optional" => field,
                "fields" => expected == "object",
                "items" => expected == "array",
                _ => false,
            };
            if !allowed {
                return Err(invalid(&format!("unexpected shape property '{key}'")));
            }
        }
        let children = match expected {
            "object" => {
                let entries = fields
                    .get("fields")
                    .and_then(Data::as_object)
                    .ok_or_else(|| invalid("object shape requires a fields object"))?;
                Children::Fields(
                    entries
                        .iter()
                        .map(|(key, value)| {
                            Shape::read(value, &field_path(path, key), true)
                                .map(|shape| (key.as_str(), shape))
                        })
                        .collect::<Result<_, _>>()?,
                )
            }
            "array" => {
                let items = fields
                    .get("items")
                    .ok_or_else(|| invalid("array shape requires an items descriptor"))?;
                Children::Items(Box::new(Shape::read(items, &format!("{path}[]"), false)?))
            }
            "str" | "bool" | "int" | "float" => Children::None,
            _ => return Err(invalid(&format!("unsupported shape type '{expected}'"))),
        };
        Ok(Self {
            children,
            expected,
            optional: flag("optional")?,
            nullable: flag("nullable")?,
        })
    }

    fn validate(&self, value: Option<&Data>, path: &str) -> Result<(), Data> {
        let failure = |kind, actual| {
            json!({
                "kind": kind,
                "operation": "json.decode",
                "path": path,
                "expected": self.expected,
                "actual": actual,
            })
        };
        let Some(value) = value else {
            return if self.optional {
                Ok(())
            } else {
                Err(failure("missing_field", "missing"))
            };
        };
        let actual = match value {
            Data::Null if self.nullable => return Ok(()),
            Data::Null => return Err(failure("null_not_allowed", "null")),
            Data::Bool(_) => "bool",
            Data::Number(n) if n.is_i64() => "int",
            Data::Number(_) => "float",
            Data::String(_) => "str",
            Data::Array(_) => "array",
            Data::Object(_) => "object",
        };
        if actual != self.expected {
            return Err(failure("type_mismatch", actual));
        }
        match (&self.children, value) {
            (Children::Fields(fields), Data::Object(object)) => {
                for (key, shape) in fields {
                    shape.validate(object.get(*key), &field_path(path, key))?;
                }
            }
            (Children::Items(shape), Data::Array(items)) => {
                for (index, item) in items.iter().enumerate() {
                    shape.validate(Some(item), &format!("{path}[{index}]"))?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn field_path(parent: &str, key: &str) -> String {
    if key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        if parent == "$" {
            key.to_owned()
        } else {
            format!("{parent}.{key}")
        }
    } else {
        format!("{parent}[{}]", json!(key))
    }
}
