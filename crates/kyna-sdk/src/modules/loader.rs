use super::{
    canonical,
    imports::{self, Import, Imported},
    issue,
    source_map::Sources,
    ModuleError, ModuleOptions,
};
use crate::{tokenize, SourceToken};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

type Exports = HashMap<String, String>;
enum Name {
    Value(String),
    Namespace(Exports),
}
pub(super) struct Loader<'a> {
    options: &'a ModuleOptions,
    stack: Vec<PathBuf>,
    loaded: HashMap<PathBuf, Exports>,
    pub(super) output: Sources,
}

impl<'a> Loader<'a> {
    pub(super) fn new(options: &'a ModuleOptions) -> Self {
        Self {
            options,
            stack: Vec::new(),
            loaded: HashMap::new(),
            output: Sources::default(),
        }
    }

    fn resolve(&self, file: &Path, request: &str) -> Option<PathBuf> {
        let dir = file.parent().unwrap_or(Path::new("."));
        for root in std::iter::once(dir).chain(self.options.paths.iter().map(PathBuf::as_path)) {
            let base = root.join(request);
            let mut candidates = vec![base.clone()];
            if base.extension().is_none() {
                for suffix in ["kyna.d", "kyna", "d.ky", "ky.d", "ky"] {
                    candidates.push(base.with_extension(suffix));
                }
            }
            for path in candidates {
                let path = canonical(&path);
                if path.exists() || self.options.overlays.contains_key(&path) {
                    return Some(path);
                }
            }
        }
        None
    }
    fn dependency(
        &mut self,
        file: &Path,
        token: SourceToken<'_>,
        import: &Import<'_>,
    ) -> Result<Exports, ModuleError> {
        let error = |code, message| issue(file, token, code, message);
        let path = self
            .resolve(file, import.path)
            .ok_or_else(|| error("K4001", format!("cannot resolve module '{}'", import.path)))?;
        if let Some(internal) = path
            .ancestors()
            .skip(1)
            .find(|p| p.file_name().is_some_and(|n| n == "internal"))
        {
            if internal
                .parent()
                .is_some_and(|root| !file.starts_with(root))
            {
                return Err(error(
                    "KSEM1042",
                    format!("use of internal package '{}' is not allowed", import.path),
                ));
            }
        }
        if let Some(first) = self.stack.iter().position(|p| p == &path) {
            let chain = self.stack[first..]
                .iter()
                .chain(std::iter::once(&path))
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(" -> ");
            return Err(error("K4002", format!("module import cycle: {chain}")));
        }
        if let Some(exports) = self.loaded.get(&path) {
            return Ok(exports.clone());
        }
        if self.stack.len() >= 128 {
            return Err(error("K4000", "module import depth exceeds 128".into()));
        }
        if path.is_dir()
            || path.to_string_lossy().ends_with(".d")
            || path.to_string_lossy().ends_with(".d.ky")
        {
            return Err(error("K4000",format!("native compilation of package directories and declaration files is unsupported: {}",path.display())));
        }
        let code = match self.options.overlays.get(&path) {
            Some(text) => text.clone(),
            None => fs::read_to_string(&path)
                .map_err(|e| error("K4000", format!("{}: {e}", path.display())))?,
        };
        self.visit(&path, &code)
    }

    pub(super) fn visit(&mut self, path: &Path, code: &str) -> Result<Exports, ModuleError> {
        let id = self.output.files.len();
        self.output.files.push(path.to_owned());
        self.stack.push(path.to_owned());
        let tokens = tokenize(code);
        let mut names = HashMap::new();
        let mut aliases = HashSet::new();
        let mut exports = Exports::new();
        let mut explicit_exports = Vec::new();
        let mut skip = HashMap::new();
        let mut depth = 0usize;
        let mut parens = 0usize;
        let mut i = 0;
        while i < tokens.len() - 1 {
            let t = tokens[i];
            let err = |code, msg| issue(path, t, code, msg);
            if let Some((kind, message)) = t.error {
                return Err(err(kind, message.to_owned()));
            }
            if t.text.starts_with("__ky_module_") {
                return Err(err(
                    "KNATIVE1000",
                    "reserved native module identifier".into(),
                ));
            }
            match t.text {
                "import" if depth == 0 => {
                    let import = imports::parse(&tokens, i).map_err(|msg| err("K2000", msg))?;
                    let dep = self.dependency(path, t, &import)?;
                    let mut bind = |local: &str, target: Name| -> Result<(), ModuleError> {
                        if names.insert(local.to_owned(), target).is_some() {
                            return Err(err(
                                "K4003",
                                format!("duplicate import binding '{local}'"),
                            ));
                        }
                        aliases.insert(local.to_owned());
                        Ok(())
                    };
                    match import.names {
                        Imported::Namespace(alias) => bind(alias, Name::Namespace(dep))?,
                        Imported::Named(pairs) => {
                            for (member, alias) in pairs {
                                let global = dep.get(member).ok_or_else(|| {
                                    err("K4004", format!("module does not export '{member}'"))
                                })?;
                                bind(alias, Name::Value(global.clone()))?;
                            }
                        }
                    }
                    skip.insert(import.start, import.end);
                    i = import.end;
                    continue;
                }
                "export" if depth == 0 => {
                    if tokens[i + 1].text == "{" {
                        let (end, items) =
                            imports::export_list(&tokens, i).map_err(|msg| err("K2000", msg))?;
                        explicit_exports.extend(items);
                        skip.insert(i, end);
                        i = end;
                        continue;
                    }
                    if !matches!(
                        tokens[i + 1].kind,
                        "fn" | "var" | "const" | "class" | "intf" | "type"
                    ) {
                        return Err(err(
                            "K2000",
                            "native modules support exported functions and bindings".into(),
                        ));
                    }
                    skip.insert(i, i + 1);
                }
                _ if depth == 0
                    && parens == 0
                    && matches!(t.kind, "fn" | "var" | "const" | "class" | "intf" | "type") =>
                {
                    let name = tokens[i + 1];
                    if name.kind == "identifier" {
                        let target = format!("__ky_module_{id}_{}", name.text);
                        if names
                            .insert(name.text.to_owned(), Name::Value(target.clone()))
                            .is_some()
                        {
                            return Err(issue(
                                path,
                                name,
                                "K4003",
                                format!("duplicate module binding '{}'", name.text),
                            ));
                        }
                        if i > 0 && tokens[i - 1].text == "export" {
                            exports.insert(name.text.to_owned(), target);
                        }
                    }
                }
                "(" | "[" => parens += 1,
                ")" | "]" => parens = parens.saturating_sub(1),
                "{" => depth += 1,
                "}" => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or_else(|| err("K2000", "unexpected '}'".into()))?
                }
                _ => (),
            }
            i += 1;
        }
        if depth != 0 {
            return Err(issue(
                path,
                *tokens.last().unwrap(),
                "K2000",
                "expected '}'",
            ));
        }
        for name in explicit_exports {
            let Some(Name::Value(target)) = names.get(name.text) else {
                return Err(issue(
                    path,
                    name,
                    "K4004",
                    format!("cannot export unresolved binding '{}'", name.text),
                ));
            };
            exports.insert(name.text.to_owned(), target.clone());
        }
        let mut delimiters = Vec::new();
        i = 0;
        while i < tokens.len() {
            if let Some(&next) = skip.get(&i) {
                i = next;
                continue;
            }
            let t = tokens[i];
            let mut spelling = t.text;
            let before = i.checked_sub(1).map(|j| tokens[j].text);
            let after = tokens.get(i + 1).map(|t| t.text);
            // An object key, a member selector and a loop label are names in their own domain.
            let property = before == Some(".")
                || (delimiters.last() == Some(&"{")
                    && matches!(before, Some("{" | ","))
                    && after == Some(":"));
            let label = matches!(before, Some("break" | "continue"))
                || (after == Some(":")
                    && tokens
                        .get(i + 2)
                        .is_some_and(|t| matches!(t.text, "loop" | "while")));
            let identifier = t.kind == "identifier" && !property && !label;
            let bound = identifier && aliases.contains(t.text);
            match t.text {
                "(" | "[" | "{" => delimiters.push(t.text),
                ")" | "]" | "}" => {
                    delimiters.pop();
                }
                _ => (),
            }
            if bound
                && (i > 0
                    && matches!(
                        tokens[i - 1].kind,
                        "fn" | "var" | "const" | "class" | "intf" | "type"
                    )
                    || tokens.get(i + 1).is_some_and(|t| t.text == ":"))
            {
                return Err(issue(
                    path,
                    t,
                    "K4003",
                    "shadowing an imported name is unsupported",
                ));
            }
            if identifier {
                if let Some(name) = names.get(t.text) {
                    spelling = match name {
                        Name::Value(name) => name,
                        Name::Namespace(members) => {
                            let member = tokens
                                .get(i + 2)
                                .filter(|m| tokens[i + 1].text == "." && m.kind == "identifier")
                                .ok_or_else(|| {
                                    issue(path, t, "K4004", "expected an exported namespace member")
                                })?;
                            i += 2;
                            members.get(member.text).ok_or_else(|| {
                                issue(
                                    path,
                                    *member,
                                    "K4004",
                                    format!("module does not export '{}'", member.text),
                                )
                            })?
                        }
                    }
                }
            }
            if bound && tokens.get(i + 1).is_some_and(|t| t.text == "=") {
                return Err(issue(
                    path,
                    t,
                    "K4003",
                    "cannot assign to an imported binding",
                ));
            }
            self.output.token(id, t, spelling);
            i += 1;
        }
        self.stack.pop();
        self.loaded.insert(path.to_owned(), exports.clone());
        Ok(exports)
    }
}
