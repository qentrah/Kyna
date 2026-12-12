//! Source tokens and byte-accurate locations shared by inspection and compilation.
#[derive(Debug, Clone, Copy)]
pub struct SourceToken<'s> {
    pub kind: &'static str,
    pub text: &'s str,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub error: Option<(&'static str, &'static str)>,
}

fn keyword(word: &str) -> &'static str {
    match word {
        "var" => "var",
        "const" => "const",
        "fn" => "fn",
        "let" => "var",
        "set" => "const",
        "func" => "fn",
        "return" => "return",
        "if" => "if",
        "else" => "else",
        "while" => "while",
        "loop" => "loop",
        "break" => "break",
        "continue" => "continue",
        "switch" => "switch",
        "case" => "case",
        "await" => "await",
        "match" => "match",
        "try" => "try",
        "catch" => "catch",
        "finally" => "finally",
        "throw" => "throw",
        "import" => "import",
        "export" => "export",
        "as" => "as",
        "class" => "class",
        "extends" => "extends",
        "implements" => "implements",
        "init" => "init",
        "new" => "new",
        "self" => "self",
        "super" => "super",
        "public" => "public",
        "private" => "private",
        "protected" => "protected",
        "static" => "static",
        "override" => "override",
        "final" => "final",
        "abstract" => "abstract",
        "intf" => "intf",
        "trait" => "trait",
        "from" => "from",
        "default" => "default",
        "type" => "type",
        "true" => "true",
        "false" => "false",
        "null" => "null",
        "int" => "int type",
        "float" => "float type",
        "num" => "num type",
        "str" => "str type",
        "char" => "char type",
        "bool" => "bool type",
        "void" => "void type",
        "any" => "any type",
        _ => "identifier",
    }
}

fn punctuation(s: &str) -> Option<(&'static str, usize)> {
    // Match the longest operator first without scanning unrelated symbols.
    let token = match s.as_bytes() {
        [b'=', b'=', ..] => ("'=='", 2),
        [b'!', b'=', ..] => ("'!='", 2),
        [b'<', b'=', ..] => ("'<='", 2),
        [b'>', b'=', ..] => ("'>='", 2),
        [b'&', b'&', ..] => ("'&&'", 2),
        [b'|', b'|', ..] => ("'||'", 2),
        [b'-', b'>', ..] => ("'->'", 2),
        [b'=', b'>', ..] => ("'=>'", 2),
        [b':', b':', ..] => ("'::'", 2),
        [b'+', ..] => ("'+'", 1),
        [b'-', ..] => ("'-'", 1),
        [b'*', ..] => ("'*'", 1),
        [b'/', ..] => ("'/'", 1),
        [b'%', ..] => ("'%'", 1),
        [b'!', ..] => ("'!'", 1),
        [b'=', ..] => ("'='", 1),
        [b'<', ..] => ("'<'", 1),
        [b'>', ..] => ("'>'", 1),
        [b'|', ..] => ("'|'", 1),
        [b'?', ..] => ("'?'", 1),
        [b'.', ..] => ("'.'", 1),
        [b',', ..] => ("','", 1),
        [b':', ..] => ("':'", 1),
        [b';', ..] => ("';'", 1),
        [b'(', ..] => ("'('", 1),
        [b')', ..] => ("')'", 1),
        [b'{', ..] => ("'{'", 1),
        [b'}', ..] => ("'}'", 1),
        [b'[', ..] => ("'['", 1),
        [b']', ..] => ("']'", 1),
        _ => return None,
    };
    Some(token)
}

type Classification = (&'static str, usize, Option<(&'static str, &'static str)>);

fn quoted(s: &str, quote: char) -> Classification {
    let mut chars = s[1..].char_indices().peekable();
    let mut count = 0;
    while let Some((i, ch)) = chars.next() {
        if ch == quote {
            if quote == '\'' && count != 1 {
                return (
                    "invalid token",
                    i + 2,
                    Some((
                        "K1004",
                        "character literal must contain exactly one character",
                    )),
                );
            }
            return (
                if quote == '"' { "string" } else { "character" },
                i + 2,
                None,
            );
        }
        if ch == '\n' {
            return (
                "invalid token",
                i + 1,
                Some(if quote == '"' {
                    ("K1002", "newline in string literal")
                } else {
                    ("K1003", "unterminated character literal")
                }),
            );
        }
        if ch == '\\' {
            chars.next();
        }
        count += 1;
    }
    (
        "invalid token",
        s.len(),
        Some(if quote == '"' {
            ("K1001", "unterminated string literal")
        } else {
            ("K1003", "unterminated character literal")
        }),
    )
}

fn classify(s: &str) -> Classification {
    let first = s.as_bytes()[0];
    if first.is_ascii_whitespace() {
        return ("", 1, None);
    }
    if first == b'#' || s.starts_with("//") {
        return ("", s.find('\n').unwrap_or(s.len()), None);
    }
    if let Some(rest) = s.strip_prefix("/*") {
        return match rest.find("*/") {
            Some(end) => ("", end + 4, None),
            None => (
                "invalid token",
                s.len(),
                Some(("K1005", "unterminated block comment")),
            ),
        };
    }
    if first == b'"' || first == b'\'' {
        return quoted(s, first as char);
    }
    if first.is_ascii_alphabetic() || first == b'_' {
        let len = s
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        return (keyword(&s[..len]), len, None);
    }
    if first.is_ascii_digit() {
        let digits = s.bytes().take_while(u8::is_ascii_digit).count();
        if s.as_bytes().get(digits) == Some(&b'.')
            && s.as_bytes().get(digits + 1).is_some_and(u8::is_ascii_digit)
        {
            return (
                "float",
                digits
                    + 1
                    + s[digits + 1..]
                        .bytes()
                        .take_while(u8::is_ascii_digit)
                        .count(),
                None,
            );
        }
        return ("integer", digits, None);
    }
    if let Some((name, len)) = punctuation(s) {
        return (name, len, None);
    }
    (
        "invalid token",
        s.chars().next().unwrap().len_utf8(),
        Some(if first == b'&' {
            ("K1006", "expected '&' after '&'")
        } else {
            ("K1000", "unexpected character")
        }),
    )
}

/// Includes the end-of-file token and recovers after lexical diagnostics.
pub fn tokenize(source: &str) -> Vec<SourceToken<'_>> {
    let (mut offset, mut line, mut column) = (0, 1, 1);
    let mut result = Vec::new();
    let mut has_for = false;
    loop {
        let rest = &source[offset..];
        let (kind, len, error) = if rest.is_empty() {
            ("end of file", 0, None)
        } else {
            classify(rest)
        };
        let text = &rest[..len];
        if !kind.is_empty() {
            has_for |= text == "for";
            result.push(SourceToken {
                kind,
                text,
                offset,
                line,
                column,
                error,
            });
        }
        if len == 0 {
            break;
        }
        for b in text.bytes() {
            if b == b'\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        offset += len;
    }
    if has_for {
        mark_for_headers(&mut result);
    }
    result
}

// A separator at header depth distinguishes a counted loop from a call to
// a function named "for". Semicolons in nested closures belong to their block.
fn mark_for_headers(tokens: &mut [SourceToken<'_>]) {
    let mut stack = Vec::new();
    for i in 0..tokens.len() {
        match tokens[i].text {
            "(" | "[" | "{" => {
                // An initializer declaration is unambiguous even if both separators
                // are missing. Let the loop parser point to the missing semicolon.
                if i > 0
                    && tokens[i - 1].text == "for"
                    && tokens[i].text == "("
                    && tokens
                        .get(i + 1)
                        .is_some_and(|t| matches!(t.kind, "var" | "const"))
                {
                    tokens[i - 1].kind = "loop";
                }
                stack.push(i);
            }
            ")" | "]" | "}" => {
                stack.pop();
            }
            ";" => {
                if let Some(&open) = stack.last() {
                    if open > 0 && tokens[open].text == "(" && tokens[open - 1].text == "for" {
                        tokens[open - 1].kind = "loop";
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn bundled_namespace(name: &str) -> bool {
    crate::frontend::bundled_namespace(name)
}

/// A file-local binding of a compiler-provided namespace.
#[doc(hidden)]
pub struct BundledImport<'s> {
    pub namespace: &'s str,
    pub alias: SourceToken<'s>,
    pub end: usize,
}

/// Recognize a contextual `use` declaration while keeping `use` available as an identifier.
/// The token stream must include the end-of-file token produced by `tokenize`.
#[doc(hidden)]
pub fn bundled_import<'s>(
    tokens: &[SourceToken<'s>],
    start: usize,
) -> Result<Option<BundledImport<'s>>, crate::DiagnosticReport> {
    if tokens[start].text != "use"
        || !tokens
            .get(start + 1)
            .is_some_and(|t| t.kind == "identifier")
    {
        return Ok(None);
    }
    let mut i = start + 1;
    let mut expect = |kind: &str, message: &str| {
        let token = tokens[i];
        if token.kind == kind {
            i += 1;
            Ok(token)
        } else {
            Err(token.coded("K2000", message))
        }
    };
    let root = expect("identifier", "expected 'std' in bundled import")?;
    if root.text != "std" {
        return Err(root.coded("K2000", "expected 'std' in bundled import"));
    }
    expect("'::'", "expected '::'")?;
    let name = expect("identifier", "expected bundled library name")?;
    let alias = if tokens[i].text == "as" {
        i += 1;
        let alias = tokens[i];
        if alias.kind != "identifier" {
            return Err(alias.coded("K2000", "expected bundled import alias"));
        }
        i += 1;
        alias
    } else {
        name
    };
    if tokens[i].text != ";" {
        return Err(tokens[i].coded("K2000", "expected ';'"));
    }
    if !crate::frontend::bundled_namespace(name.text) {
        return Err(name.coded(
            "K4004",
            format!("unknown bundled library 'std::{}'", name.text),
        ));
    }
    Ok(Some(BundledImport {
        namespace: name.text,
        alias,
        end: i + 1,
    }))
}

impl SourceToken<'_> {
    pub(crate) fn location(self) -> crate::SourceLocation {
        crate::SourceLocation {
            file: String::new(),
            start: self.offset,
            end: self.offset + self.text.len(),
            line: self.line,
            column: self.column,
        }
    }

    pub(crate) fn error(self, message: impl Into<String>) -> crate::DiagnosticReport {
        self.coded("K0000", message)
    }

    pub(crate) fn coded(
        self,
        code: &'static str,
        message: impl Into<String>,
    ) -> crate::DiagnosticReport {
        let (code, message) = match self.error {
            Some((code, message)) => (code, message.to_owned()),
            None => (code, message.into()),
        };
        crate::Diagnostic {
            code,
            message,
            start: self.offset,
            end: self.offset + self.text.len(),
            line: self.line,
            column: self.column,
        }
        .into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn operators_match_longest_spelling_and_recover_at_a_byte_boundary() {
        let source = "== != <= >= && || -> => :: + - * / % ! = < > | ? . , : ; ( ) { } [ ]";
        let tokens = super::tokenize(source);
        assert_eq!(tokens.len(), source.split_whitespace().count() + 1);
        for (token, spelling) in tokens.iter().zip(source.split_whitespace()) {
            assert_eq!(token.kind, format!("'{spelling}'"));
            assert_eq!(token.text, spelling);
            assert_eq!(token.column, token.offset + 1);
        }
        let tokens = super::tokenize("/*π*/\r\n===&&&λ->");
        assert_eq!(
            tokens.iter().map(|t| t.text).collect::<Vec<_>>(),
            ["==", "=", "&&", "&", "λ", "->", ""]
        );
        assert_eq!(tokens[3].error.unwrap().0, "K1006");
        assert_eq!(tokens[4].error.unwrap().0, "K1000");
        assert_eq!((tokens[5].line, tokens[5].column), (2, 9));
    }
}
