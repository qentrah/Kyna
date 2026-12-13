use crate::SourceToken;

#[derive(Debug)]
pub(super) enum Imported<'a> {
    Builtin(&'a str),
    Namespace(&'a str),
    Named(Vec<(&'a str, &'a str)>),
}

pub(super) struct Import<'a> {
    pub start: usize,
    pub end: usize,
    pub types_only: bool,
    pub path: &'a str,
    pub names: Imported<'a>,
}

struct Cursor<'a, 's> {
    tokens: &'a [SourceToken<'s>],
    i: usize,
}
impl<'s> Cursor<'_, 's> {
    fn peek(&self) -> SourceToken<'s> {
        self.tokens[self.i]
    }
    fn take(&mut self, text: &str) -> bool {
        if self.peek().text != text {
            return false;
        }
        self.i += 1;
        true
    }
    fn expect(&mut self, text: &str) -> Result<(), String> {
        self.take(text)
            .then_some(())
            .ok_or_else(|| format!("expected '{text}' in import"))
    }
    fn name(&mut self) -> Result<&'s str, String> {
        let name = self.peek();
        if name.kind != "identifier" {
            return Err("expected import name".into());
        }
        self.i += 1;
        Ok(name.text)
    }
    fn path(&mut self) -> Result<&'s str, String> {
        let token = self.peek();
        if token.kind != "string" {
            return Err("expected quoted module path".into());
        }
        self.i += 1;
        Ok(&token.text[1..token.text.len() - 1])
    }
}

/// Keep `include` contextual so existing variables and calls named include still work.
pub(super) fn starts(tokens: &[SourceToken<'_>], i: usize) -> bool {
    tokens[i].kind == "import"
        || (tokens[i].text == "include"
            && tokens
                .get(i + 1)
                .is_some_and(|t| matches!(t.kind, "identifier" | "string")))
}

fn implicit_name(path: &str) -> Result<&str, String> {
    let file = path.rsplit('/').next().unwrap_or_default();
    let name = [
        ".kyna.d", ".d.ky", ".ky.d", ".t.ky", ".t.kyna", ".kyna", ".ky",
    ]
    .into_iter()
    .find_map(|suffix| file.strip_suffix(suffix))
    .unwrap_or(file);
    let token = crate::tokenize(name)[0];
    if token.kind == "identifier" && token.text == name {
        Ok(name)
    } else {
        Err("expected 'as <name>' after this include path".into())
    }
}

pub(super) fn parse<'s>(
    tokens: &[SourceToken<'s>],
    start: usize,
    interactive: bool,
) -> Result<Import<'s>, String> {
    let mut c = Cursor {
        tokens,
        i: start + 1,
    };
    if tokens[start].text == "include" {
        let quoted = c.peek().kind == "string";
        let path = if quoted { c.path()? } else { c.name()? };
        let names = if !quoted && kyna_compiler::namespaces::members(path).is_some() {
            Imported::Builtin(path)
        } else {
            Imported::Namespace(if c.take("as") {
                c.name()?
            } else {
                implicit_name(path)?
            })
        };
        if !c.take(";") && !(interactive && c.peek().text.is_empty()) {
            return Err("expected ';' after include".into());
        }
        return Ok(Import {
            start,
            end: c.i,
            types_only: false,
            path,
            names,
        });
    }
    let types_only = c.take("type");
    let (names, path) = if c.peek().kind == "string" {
        let path = c.path()?;
        c.expect("as")?;
        (Imported::Namespace(c.name()?), path)
    } else {
        let names = if c.take("*") {
            c.expect("as")?;
            Imported::Namespace(c.name()?)
        } else {
            let mut pairs = vec![];
            let named = if c.peek().kind == "identifier" {
                pairs.push(("default", c.name()?));
                if c.take(",") {
                    c.expect("{")?;
                    true
                } else {
                    false
                }
            } else {
                c.expect("{")?;
                true
            };
            if named {
                while !c.take("}") {
                    let original = c.name()?;
                    let local = if c.take("as") { c.name()? } else { original };
                    pairs.push((original, local));
                    if !c.take(",") {
                        c.expect("}")?;
                        break;
                    }
                }
            }
            Imported::Named(pairs)
        };
        c.expect("from")?;
        (names, c.path()?)
    };
    if !interactive || !c.peek().text.is_empty() {
        c.expect(";")?;
    }
    Ok(Import {
        start,
        types_only,
        end: c.i,
        names,
        path,
    })
}

pub(super) fn export_list<'s>(
    tokens: &[SourceToken<'s>],
    start: usize,
) -> Result<(usize, Vec<SourceToken<'s>>), String> {
    let mut c = Cursor {
        tokens,
        i: start + 2,
    };
    let mut exports = Vec::new();
    while !c.take("}") {
        exports.push(c.peek());
        c.name()?;
        if !c.take(",") {
            c.expect("}")?;
            break;
        }
    }
    c.expect(";")?;
    Ok((c.i, exports))
}
