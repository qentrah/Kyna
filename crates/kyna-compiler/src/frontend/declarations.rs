//! Source locations retained for the public syntax-inspection view.
use super::lexer::Token;

#[derive(Debug, Clone)]
pub struct Declaration {
    pub kind: &'static str,
    pub name: String,
    pub exported: bool,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

pub(super) fn declaration(tokens: &[Token<'_>], first_assignment: bool) -> Declaration {
    let first = tokens[0];
    let second = tokens.get(1).copied().unwrap_or(first);
    let (kind, name, at) = match first.text {
        "include" if second.kind == "identifier" => ("include", second.text, first),
        "async" if matches!(second.text, "fn" | "func") => ("function", tokens[2].text, tokens[2]),
        "fn" | "func" => ("function", second.text, second),
        "enum" => ("enum", second.text, second),
        "class" => ("class", second.text, second),
        "intf" => ("interface", second.text, second),
        "type" => ("type", second.text, second),
        "var" | "let" => ("var", second.text, first),
        "const" | "set" => ("const", second.text, first),
        "{" => ("block", "", first),
        "if" => ("if", "", first),
        "while" => ("while", "", first),
        "for" if first.kind == "loop" => ("loop", "", first),
        "loop" => ("loop", "", first),
        "switch" => ("switch", "", first),
        "throw" => ("throw", "", first),
        "try" => ("try", "", first),
        _ if first_assignment => ("var", first.text, first),
        _ if second.text == ":" => {
            let at = tokens[2];
            (if at.text == "while" { "while" } else { "loop" }, "", at)
        }
        _ => {
            let mut depth = 0;
            let mut at = tokens[tokens.len().saturating_sub(2)];
            for t in tokens {
                match t.text {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    "=" if depth == 0 => {
                        at = *t;
                        break;
                    }
                    _ => {}
                }
            }
            ("expression", "", at)
        }
    };
    Declaration {
        kind,
        name: name.to_owned(),
        exported: false,
        offset: at.offset,
        line: at.line,
        column: at.column,
        end_line: at.line,
        end_column: at.column + at.text.len(),
    }
}
