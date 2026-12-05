use super::bytes;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

const HELP: &str = "Usage: ky fmt [options] [<path>|-]...

Format source files, directories, or standard input (-).
With no paths, format the project directory or the current directory.

Options:
  --check         Report files that need formatting without writing them
  -q, --quiet     Suppress file status messages
  -h, --help      Print help";

fn collect(path: &Path, files: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    if !path.is_dir() {
        files.insert(path.to_owned());
        return Ok(());
    }
    for item in fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))? {
        let entry = item.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let p = entry.path();
        if ty.is_dir() && entry.file_name() != ".git" {
            collect(&p, files)?;
        } else if !ty.is_dir()
            && matches!(p.extension().and_then(|s| s.to_str()), Some("ky" | "kyna"))
        {
            files.insert(p);
        }
    }
    Ok(())
}

pub(super) fn run(args: &[OsString]) -> Result<(), String> {
    if args.iter().any(crate::is_help) {
        println!("{HELP}");
        return Ok(());
    }
    let (mut check, mut quiet) = (false, false);
    let mut files = BTreeSet::new();
    let mut explicit = false;
    for arg in args {
        match arg.to_str() {
            Some("--check") => check = true,
            Some("--quiet" | "-q") => quiet = true,
            Some("--no-color" | "--no-interactive") => {}
            _ => {
                explicit = true;
                collect(Path::new(arg), &mut files)?;
            }
        }
    }
    if !explicit {
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        collect(
            cwd.ancestors()
                .find(|p| p.join("kyna.toml").is_file())
                .unwrap_or(&cwd),
            &mut files,
        )?;
    }
    let mut changed = false;
    for path in files {
        let data = bytes(&path)?;
        let src = std::str::from_utf8(&data).map_err(|e| e.to_string())?;
        let formatted = format_source(src);
        if path == Path::new("-") {
            print!("{formatted}");
        } else if formatted != src {
            changed = true;
            if !check {
                fs::write(&path, formatted).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            if !quiet {
                println!(
                    "{} {}",
                    if check { "would format" } else { "formatted" },
                    path.display()
                );
            }
        }
    }
    if check && changed {
        Err(String::new())
    } else {
        Ok(())
    }
}

fn op(s: &str) -> bool {
    matches!(
        s,
        "=" | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "=="
            | "!="
            | "<"
            | ">"
            | "<="
            | ">="
            | "&&"
            | "||"
            | "->"
            | "=>"
            | "+="
            | "-="
            | "*="
            | "/="
    )
}

fn format_source(source: &str) -> String {
    let mut out = String::new();
    let mut indent = 0usize;
    let mut blank = false;
    let mut in_comment = false;
    for line in source.lines() {
        let trimmed = line.trim_matches([' ', '\t', '\r']);
        if trimmed.is_empty() {
            if !blank {
                out.push('\n');
            }
            blank = true;
            continue;
        }
        blank = false;
        let mut tokens = Vec::new();
        let mut rest = trimmed;
        let mut comment = "";
        while !rest.is_empty() {
            if in_comment || rest.starts_with("/*") {
                // Preserve multiline comment contents.
                if let Some(end) = rest.find("*/") {
                    tokens.push(&rest[..end + 2]);
                    rest = &rest[end + 2..];
                    in_comment = false;
                    continue;
                }
                comment = rest;
                in_comment = true;
                break;
            }
            let ch = rest.chars().next().unwrap();
            if ch.is_whitespace() {
                rest = &rest[ch.len_utf8()..];
                continue;
            }
            if ch == '#' || rest.starts_with("//") {
                comment = rest;
                break;
            }
            let len = if matches!(ch, '"' | '\'') {
                let mut it = rest.char_indices().skip(1);
                let mut end = rest.len();
                while let Some((i, c)) = it.next() {
                    if c == '\\' {
                        it.next();
                    } else if c == ch {
                        end = i + 1;
                        break;
                    }
                }
                end
            } else if ch.is_ascii_alphanumeric() || ch == '_' {
                rest.bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count()
            } else if rest.get(..2).is_some_and(|s| s == "::" || op(s)) {
                2
            } else {
                ch.len_utf8()
            };
            tokens.push(&rest[..len]);
            rest = &rest[len..];
        }
        let leading = tokens.first() == Some(&"}");
        let display_indent = indent.saturating_sub(usize::from(leading));
        out.push_str(&"    ".repeat(display_indent));
        let mut prev = "";
        for &tok in &tokens {
            let mut space = !prev.is_empty()
                && !matches!(tok, "," | ";" | ")" | "]" | "." | ":" | "::")
                && !matches!(prev, "(" | "[" | "." | "::");
            if tok == "(" {
                space = matches!(prev, "if" | "while" | "for" | "switch" | "catch");
            }
            if tok == "{" || prev == "}" || prev == ":" || op(tok) || op(prev) {
                space = !prev.is_empty();
            }
            if space {
                out.push(' ');
            }
            out.push_str(tok);
            match tok {
                "{" => indent += 1,
                "}" => indent = indent.saturating_sub(1),
                _ => {}
            }
            prev = tok;
        }
        if !comment.is_empty() {
            if !tokens.is_empty() {
                out.push_str("  ");
            }
            out.push_str(comment);
        }
        out.push('\n');
    }
    if out.is_empty() {
        out.push('\n');
    }
    out
}
