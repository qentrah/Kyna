//! Lexical value bindings which take precedence over module-level rewrites.
use crate::SourceToken;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

#[derive(Default)]
pub(super) struct LocalNames<'a> {
    ranges: HashMap<&'a str, Vec<Range<usize>>>,
    type_names: HashSet<usize>,
}

impl<'a> LocalNames<'a> {
    pub(super) fn collect(tokens: &[SourceToken<'a>], mapped: impl Fn(&str) -> bool) -> Self {
        let mut result = Self::default();
        let mut stack = Vec::new();
        let mut close = vec![tokens.len(); tokens.len()];
        for (i, token) in tokens.iter().enumerate() {
            match token.text {
                "{" | "[" | "(" => stack.push(i),
                "}" | "]" | ")" => {
                    if let Some(open) = stack.pop() {
                        close[open] = i;
                    }
                }
                _ => {}
            }
        }
        let text = |i| tokens.get(i).map(|t: &SourceToken<'_>| t.text);
        let mut classes = Vec::new();
        let mut scopes: Vec<(usize, usize)> = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            while scopes.last().is_some_and(|&(_, end)| i >= end) {
                scopes.pop();
            }
            while classes.last().is_some_and(|&end| i >= end) {
                classes.pop();
            }
            let prev = i.checked_sub(1).and_then(text);
            let in_class = scopes
                .last()
                .is_some_and(|&(_, end)| Some(&end) == classes.last());
            if matches!(token.kind, "var" | "const") && text(i + 2) == Some(":") {
                result.annotation(tokens, i + 3);
            }
            if matches!(token.kind, "class" | "intf") {
                if let Some(body) = (i + 1..tokens.len())
                    .take_while(|&j| !matches!(tokens[j].text, ";" | "}"))
                    .find(|&j| tokens[j].text == "{")
                {
                    classes.push(close[body]);
                }
            }
            if token.text == "(" {
                let named_function = i >= 2 && tokens[i - 2].kind == "fn";
                let handler = prev == Some("catch");
                let arrow = text(i + 2) == Some(":")
                    || text(i + 1) == Some(")") && text(i + 2) == Some("=>");
                if named_function || handler || arrow || in_class && prev == Some("init") {
                    let end = close[i];
                    if text(end + 1) == Some(":") {
                        result.annotation(tokens, end + 2);
                    }
                    let body = (end.saturating_add(1)..tokens.len())
                        .take_while(|&j| !matches!(tokens[j].text, ";" | "}"))
                        .find(|&j| tokens[j].text == "{");
                    let mut j = i + 1;
                    while j < end {
                        let parameter = tokens[j];
                        if (j == i + 1 || text(j - 1) == Some(",")) && text(j + 1) == Some(":") {
                            result.annotation(tokens, j + 2);
                        }
                        if mapped(parameter.text)
                            && (j == i + 1 || text(j - 1) == Some(","))
                            && (handler || text(j + 1) == Some(":"))
                        {
                            result.bind(parameter.text, j..j + 1);
                            if let Some(body) = body {
                                result.bind(parameter.text, body + 1..close[body]);
                            }
                        }
                        j = next(tokens, &close, j);
                    }
                }
                if i > 0
                    && tokens[i - 1].kind == "loop"
                    && text(close[i].saturating_add(1)) == Some("{")
                {
                    scopes.push((i, close[close[i] + 1]));
                }
            }
            if token.text == "{" {
                scopes.push((i, close[i]));
                continue;
            }
            let Some(&(open, end)) = scopes.last() else {
                continue;
            };
            if token.kind != "identifier" {
                continue;
            }
            let annotated = !in_class
                && text(i + 1) == Some(":")
                && (matches!(prev, Some("{" | "}" | ";"))
                    || i == open + 1 && text(open) == Some("("))
                && annotation_end(tokens, i + 2).is_some_and(|j| text(j) == Some("="));
            if annotated {
                result.annotation(tokens, i + 2);
            }
            if !mapped(token.text) {
                continue;
            }
            let inferred_field = text(i + 1) == Some("=")
                && matches!(
                    prev,
                    Some("{" | "}" | ";" | "static" | "public" | "protected" | "private" | "final")
                );
            if in_class
                && (inferred_field
                    || text(i + 1) == Some(":")
                    || i > 0 && tokens[i - 1].kind == "fn")
            {
                result.bind(token.text, i..i + 1);
                continue;
            }
            match i.checked_sub(1).map(|j| tokens[j].kind) {
                Some("fn") => result.bind(token.text, open + 1..end),
                previous if annotated || matches!(previous, Some("var" | "const")) => {
                    result.bind(token.text, i..i + 1);
                    // The initializer resolves in the enclosing scope. The new
                    // binding starts at the next statement or loop condition.
                    let mut j = i + 1;
                    while j < end && tokens[j].text != ";" {
                        j = next(tokens, &close, j);
                    }
                    result.bind(token.text, j..end);
                }
                _ => {}
            }
        }
        for ranges in result.ranges.values_mut() {
            ranges.sort_unstable_by_key(|r| r.start);
            let mut merged: Vec<Range<usize>> = Vec::new();
            for range in ranges.drain(..) {
                if let Some(prev) = merged.last_mut().filter(|p| p.end >= range.start) {
                    prev.end = prev.end.max(range.end);
                } else {
                    merged.push(range);
                }
            }
            *ranges = merged;
        }
        result
    }

    // Type references occupy a separate name space from local value bindings.
    fn annotation(&mut self, tokens: &[SourceToken<'_>], start: usize) {
        let end = annotation_end(tokens, start).unwrap_or(tokens.len());
        self.type_names.extend((start..end).filter(|&i| {
            tokens[i]
                .text
                .starts_with(|c: char| c.is_alphabetic() || c == '_')
        }));
    }

    fn bind(&mut self, name: &'a str, scope: Range<usize>) {
        if !scope.is_empty() {
            self.ranges.entry(name).or_default().push(scope);
        }
    }

    pub(super) fn contains(&self, name: &str, at: usize) -> bool {
        !self.type_names.contains(&at)
            && self.ranges.get(name).is_some_and(|ranges| {
                let i = ranges.partition_point(|r| r.end <= at);
                ranges.get(i).is_some_and(|r| r.contains(&at))
            })
    }
}

fn annotation_end(tokens: &[SourceToken<'_>], start: usize) -> Option<usize> {
    let mut nesting = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        match token.text {
            "(" | "<" => nesting += 1,
            ")" | ">" if nesting > 0 => nesting -= 1,
            "," if nesting > 0 => {}
            "." | "|" | "?" | ":" => {}
            word if word.starts_with(|c: char| c.is_alphabetic() || c == '_') => {}
            _ => return Some(index),
        }
    }
    None
}

fn next(tokens: &[SourceToken<'_>], close: &[usize], i: usize) -> usize {
    match tokens[i].text {
        "{" | "[" | "(" => close[i] + 1,
        _ => i + 1,
    }
}
