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
    let (symbol, name) = [
        ("==", "'=='"),
        ("!=", "'!='"),
        ("<=", "'<='"),
        (">=", "'>='"),
        ("&&", "'&&'"),
        ("||", "'||'"),
        ("->", "'->'"),
        ("=>", "'=>'"),
        ("+", "'+'"),
        ("-", "'-'"),
        ("*", "'*'"),
        ("/", "'/'"),
        ("%", "'%'"),
        ("!", "'!'"),
        ("=", "'='"),
        ("<", "'<'"),
        (">", "'>'"),
        ("|", "'|'"),
        ("?", "'?'"),
        (".", "'.'"),
        (",", "','"),
        (":", "':'"),
        (";", "';'"),
        ("(", "'('"),
        (")", "')'"),
        ("{", "'{'"),
        ("}", "'}'"),
        ("[", "'['"),
        ("]", "']'"),
    ]
    .into_iter()
    .find(|(symbol, _)| s.starts_with(symbol))?;
    Some((name, symbol.len()))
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
