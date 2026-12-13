use super::Diagnostic;

#[derive(Clone, Copy)]
pub(super) struct Token<'s> {
    pub for_header: bool,
    pub text: &'s str,
    pub start: usize,
    pub line: usize,
    pub column: usize,
}

impl Token<'_> {
    pub fn error(self, message: impl Into<String>) -> Diagnostic {
        self.coded("K0000", message)
    }

    pub fn coded(self, code: &'static str, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            code,
            message: message.into(),
            start: self.start,
            end: self.start + self.text.len(),
            line: self.line,
            column: self.column,
        }
    }
}

pub(super) fn scan(source: &str) -> Result<Vec<Token<'_>>, Diagnostic> {
    crate::source::tokenize(source)
        .into_iter()
        .map(|item| {
            let token = Token {
                for_header: item.kind == "loop" && item.text == "for",
                text: item.text,
                start: item.offset,
                line: item.line,
                column: item.column,
            };
            match item.error {
                Some((code, message)) => Err(token.coded(code, message)),
                None => Ok(token),
            }
        })
        .collect()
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
