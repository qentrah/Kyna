use super::Diagnostic;
pub(super) use crate::source::SourceToken as Token;

pub(super) fn scan(source: &str) -> Result<Vec<Token<'_>>, Diagnostic> {
    let tokens = crate::source::tokenize(source);
    for token in &tokens {
        if let Some((code, message)) = token.error {
            return Err(token.coded(code, message));
        }
    }
    Ok(tokens)
}

pub(super) fn decode_string(token: &str) -> String {
    let mut chars = token[1..token.len() - 1].chars();
    let mut value = String::new();
    while let Some(ch) = chars.next() {
        value.push(if ch == '\\' {
            match chars.next().expect("lexer validated string") {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                escaped => escaped,
            }
        } else {
            ch
        });
    }
    value
}
