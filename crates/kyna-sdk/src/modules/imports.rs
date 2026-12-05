use crate::SourceToken;

#[derive(Debug)]
pub(super) enum Imported<'a> {
    Namespace(&'a str),
    Named(Vec<(&'a str, &'a str)>),
}

pub(super) struct Import<'a> {
    pub start: usize,
    pub end: usize,
    pub types_only: bool,
    pub path: SourceToken<'a>,
    pub names: Imported<'a>,
}

impl<'a> Import<'a> {
    pub fn request(&self) -> &'a str {
        &self.path.text[1..self.path.text.len() - 1]
    }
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
    fn path(&mut self) -> Result<SourceToken<'s>, String> {
        let token = self.peek();
        if token.kind != "string" {
            return Err("expected quoted module path".into());
        }
        self.i += 1;
        Ok(token)
    }
}

pub(super) fn parse<'s>(tokens: &[SourceToken<'s>], start: usize) -> Result<Import<'s>, String> {
    let mut c = Cursor {
        tokens,
        i: start + 1,
    };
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
    c.expect(";")?;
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
