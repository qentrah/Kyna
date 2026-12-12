use super::{json, Data};
use std::collections::BTreeMap;

pub fn json_decode(source: &str, descriptor: &Data) -> Data {
    outcome(Shape::<&str>::read(descriptor, "$", false).and_then(|shape| shape.decode(source)))
}

/// A reusable snapshot. Invalid descriptors keep the same error as json_decode.
pub struct JsonValidator(Result<Shape<String>, Data>);

impl JsonValidator {
    pub fn prepare(descriptor: &Data) -> Self {
        Self(Shape::read(descriptor, "$", false))
    }

    pub fn decode(&self, source: &str) -> Data {
        outcome(match &self.0 {
            Ok(shape) => shape.decode(source),
            Err(error) => Err(error.clone()),
        })
    }
}

fn outcome(result: Result<Data, Data>) -> Data {
    match result {
        Ok(value) => json!({ "ok": true, "value": value, "error": null }),
        Err(error) => json!({ "ok": false, "value": null, "error": error }),
    }
}

struct Shape<K> {
    children: Children<K>,
    expected: K,
    min_length: Option<u64>,
    max_length: Option<u64>,
    optional: bool,
    nullable: bool,
}

enum Children<K> {
    None,
    Fields(BTreeMap<K, Shape<K>>),
    Items(Box<Shape<K>>),
}

impl<K: Ord + AsRef<str>> Shape<K> {
    fn read<'a>(descriptor: &'a Data, path: &str, field: bool) -> Result<Self, Data>
    where
        K: From<&'a str>,
    {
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
                "minLength" | "maxLength" => expected == "str",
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
                                .map(|shape| (K::from(key.as_str()), shape))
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
        let bound = |key: &str| {
            fields
                .get(key)
                .map(|v| {
                    v.as_u64()
                        .ok_or_else(|| invalid(&format!("{key} must be a nonnegative integer")))
                })
                .transpose()
        };
        let min_length = bound("minLength")?;
        let max_length = bound("maxLength")?;
        if matches!((min_length, max_length), (Some(min), Some(max)) if min > max) {
            return Err(invalid("minLength exceeds maxLength"));
        }
        Ok(Self {
            min_length,
            max_length,
            children,
            expected: K::from(expected),
            optional: flag("optional")?,
            nullable: flag("nullable")?,
        })
    }

    fn decode(&self, source: &str) -> Result<Data, Data> {
        let value = serde_json::from_str(source).map_err(|error| {
            json!({
                "kind": "malformed_json",
                "operation": "json.decode",
                "line": error.line(),
                "column": error.column(),
                "message": error.to_string(),
            })
        })?;
        self.validate(Some(&value), "$")?;
        Ok(value)
    }

    fn validate(&self, value: Option<&Data>, path: &str) -> Result<(), Data> {
        let failure = |kind, actual| {
            json!({
                "kind": kind,
                "operation": "json.decode",
                "path": path,
                "expected": self.expected.as_ref(),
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
        if actual != self.expected.as_ref() {
            return Err(failure("type_mismatch", actual));
        }
        if let Some(text) = value
            .as_str()
            .filter(|_| self.min_length.is_some() || self.max_length.is_some())
        {
            let length = text.chars().count() as u64;
            if self.min_length.is_some_and(|min| length < min)
                || self.max_length.is_some_and(|max| length > max)
            {
                return Err(
                    json!({"operation":"json.decode", "kind":"string_length", "path":path,
                    "length":length, "minLength":self.min_length, "maxLength":self.max_length}),
                );
            }
        }
        match (&self.children, value) {
            (Children::Fields(fields), Data::Object(object)) => {
                for (key, shape) in fields {
                    shape.validate(object.get(key.as_ref()), &field_path(path, key.as_ref()))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_strings_count_unicode_scalars_and_preserve_field_paths() {
        let shape =
            json!({"type":"object","fields":{"name":{"type":"str","minLength":1,"maxLength":2}}});
        for name in ["é", "🚀é"] {
            assert_eq!(
                json_decode(&json!({"name":name}).to_string(), &shape)["ok"],
                true
            );
        }
        for (name, length) in [("", 0), ("🚀e\u{301}", 3)] {
            let result = json_decode(&json!({"name":name}).to_string(), &shape);
            assert_eq!(result["error"]["kind"], "string_length");
            assert_eq!(result["error"]["length"], length);
            assert_eq!(result["error"]["path"], "name");
        }
        for invalid in [
            json!({"type":"str","minLength":3,"maxLength":2}),
            json!({"type":"str","maxLength":-1}),
            json!({"type":"int","maxLength":2}),
        ] {
            assert_eq!(
                json_decode("null", &invalid)["error"]["kind"],
                "invalid_shape"
            );
        }
    }
}

#[test]
fn snapshot_keeps_nested_paths_and_outcomes_after_descriptor_edits() {
    let mut shape = json!({"type":"array","items":{"type":"object","fields":{
        "display name":{"type":"str","minLength":1,"maxLength":2},
        "alias":{"type":"str","optional":true,"nullable":true}
    }}});
    let original = shape.clone();
    let validator = JsonValidator::prepare(&shape);
    shape["items"]["fields"]["display name"]["maxLength"] = json!(1);
    let valid = r#"[{"display name":"é🙂","alias":null}]"#;
    assert_ne!(validator.decode(valid), json_decode(valid, &shape));
    for payload in [
        valid,
        "[",
        "null",
        "[{}]",
        r#"[{"display name":"x"},{"display name":"abc"}]"#,
        r#"[{"display name":false}]"#,
    ] {
        assert_eq!(validator.decode(payload), json_decode(payload, &original));
    }
    let broken = json!({"type":"array"});
    assert_eq!(
        JsonValidator::prepare(&broken).decode("["),
        json_decode("[", &broken)
    );
}
