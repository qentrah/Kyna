use crate::{json, Data, Result};

mod decode;
pub use decode::{json_decode, JsonValidator};

pub fn json_parse(source: &str) -> Result<Data> {
    serde_json::from_str(source).map_err(|e| ("K5100", format!("invalid JSON: {e}")))
}

pub fn toml_parse(source: &str) -> Result<Data> {
    let table: toml::Table = source
        .parse()
        .map_err(|e| ("KFORMAT1001", format!("invalid TOML: {e}")))?;
    fn convert(v: toml::Value) -> Data {
        match v {
            toml::Value::Datetime(dt) => json!(dt.to_string()),
            toml::Value::Array(items) => Data::Array(items.into_iter().map(convert).collect()),
            toml::Value::Table(items) => {
                Data::Object(items.into_iter().map(|(k, v)| (k, convert(v))).collect())
            }
            other => json!(other),
        }
    }
    Ok(convert(toml::Value::Table(table)))
}

pub fn toml_stringify(value: &Data) -> Result<String> {
    toml::to_string(value).map_err(|e| ("KFORMAT1002", format!("cannot encode TOML: {e}")))
}

pub fn xml_parse(source: &str) -> Result<Data> {
    let doc = roxmltree::Document::parse(source)
        .map_err(|e| ("KFORMAT1101", format!("invalid XML: {e}")))?;
    fn node(n: roxmltree::Node<'_, '_>, source: &str, depth: usize) -> Result<Data> {
        if depth > 256 {
            return Err(("KFORMAT1101", "XML nesting exceeds 256 elements".into()));
        }
        let mut attrs = serde_json::Map::new();
        for a in n.attributes() {
            attrs.insert(source[a.range_qname()].into(), json!(a.value()));
        }
        for ns in n.namespaces() {
            if n.parent_element().is_some_and(|p| {
                p.namespaces()
                    .any(|other| other.name() == ns.name() && other.uri() == ns.uri())
            }) {
                continue;
            }
            let key = ns
                .name()
                .map(|n| format!("xmlns:{n}"))
                .unwrap_or_else(|| "xmlns".to_owned());
            attrs.insert(key, json!(ns.uri()));
        }
        let mut text = String::new();
        let mut children = vec![];
        for c in n.children() {
            if c.is_element() {
                children.push(node(c, source, depth + 1)?)
            } else if c.is_text() {
                text.push_str(c.text().unwrap_or_default())
            }
        }
        let opening = &source[n.range().start + 1..];
        let tag = opening
            .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .next()
            .unwrap();
        Ok(json!({"name":tag,"attributes":attrs,"text":text,"children":children}))
    }
    node(doc.root_element(), source, 0)
}

pub fn xml_stringify(value: &Data) -> Result<String> {
    fn bad(s: &str) -> (&'static str, String) {
        ("KFORMAT1102", s.into())
    }
    fn escape(s: &str, attr: bool) -> String {
        let out = s
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        if attr {
            out.replace('"', "&quot;")
                .replace('\n', "&#10;")
                .replace('\r', "&#13;")
                .replace('\t', "&#9;")
        } else {
            out
        }
    }
    fn name(s: &str) -> Result<&str> {
        if s.is_empty()
            || s.chars()
                .any(|c| c.is_whitespace() || "<>&=/\"'".contains(c))
        {
            return Err(bad("invalid XML name"));
        }
        Ok(s)
    }
    fn write(v: &Data, out: &mut String, depth: usize) -> Result<()> {
        if depth > 256 {
            return Err(bad("XML nesting exceeds 256 elements"));
        }
        let tag = name(
            v.get("name")
                .and_then(Data::as_str)
                .ok_or_else(|| bad("XML node requires a name"))?,
        )?;
        out.push('<');
        out.push_str(tag);
        if let Some(attrs) = v.get("attributes") {
            for (k, a) in attrs
                .as_object()
                .ok_or_else(|| bad("attributes must be an object"))?
            {
                out.push(' ');
                out.push_str(name(k)?);
                out.push_str("=\"");
                out.push_str(&escape(
                    a.as_str()
                        .ok_or_else(|| bad("attribute value must be a string"))?,
                    true,
                ));
                out.push('"');
            }
        }
        let text = v
            .get("text")
            .map(|v| v.as_str().ok_or_else(|| bad("text must be a string")))
            .transpose()?
            .unwrap_or_default();
        let children = v
            .get("children")
            .map(|v| v.as_array().ok_or_else(|| bad("children must be an array")))
            .transpose()?
            .map(Vec::as_slice)
            .unwrap_or_default();
        if text.is_empty() && children.is_empty() {
            out.push_str(" />");
            return Ok(());
        }
        out.push('>');
        out.push_str(&escape(text, false));
        for child in children {
            write(child, out, depth + 1)?
        }
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
        Ok(())
    }
    let mut out = String::from("<?xml version=\"1.0\"?>\n");
    write(value, &mut out, 0)?;
    out.push('\n');
    roxmltree::Document::parse(&out).map_err(|e| bad(&e.to_string()))?;
    Ok(out)
}
