use super::{
    cache::{self, Edit, Pending},
    canonical,
    imports::{self, Import, Imported},
    issue,
    package::Package,
    source_map::Sources,
    ModuleError, ModuleOptions,
};
use crate::{tokenize, SourceToken};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(super) struct Export {
    symbol: String,
    is_type: bool,
}
type Exports = HashMap<String, Export>;
enum Name {
    Value(Export),
    Namespace(Exports, bool),
}
pub(super) struct Loader<'a> {
    options: &'a ModuleOptions,
    package_roots: &'a HashMap<String, Option<PathBuf>>,
    stack: Vec<PathBuf>,
    directories: HashMap<PathBuf, Package>,
    siblings: HashMap<PathBuf, HashMap<PathBuf, Exports>>,
    dependencies: HashMap<PathBuf, Vec<PathBuf>>,
    stamps: HashMap<PathBuf, [u8; 32]>,
    pending: Vec<Pending>,
    runtime_edges: HashMap<PathBuf, Vec<PathBuf>>,
    loaded: HashMap<PathBuf, Exports>,
    pub(super) output: Sources,
}

impl<'a> Loader<'a> {
    pub(super) fn new(
        options: &'a ModuleOptions,
        package_roots: &'a HashMap<String, Option<PathBuf>>,
    ) -> Self {
        Self {
            options,
            package_roots,
            stack: Vec::new(),
            directories: HashMap::new(),
            siblings: HashMap::new(),
            dependencies: HashMap::new(),
            stamps: HashMap::new(),
            pending: Vec::new(),
            runtime_edges: HashMap::new(),
            loaded: HashMap::new(),
            output: Sources::default(),
        }
    }

    pub(super) fn inputs(&self) -> Vec<PathBuf> {
        let mut inputs = self.output.files.clone();
        inputs.extend(
            self.directories
                .values()
                .flat_map(|p| p.parts.iter().map(|f| f.path.clone())),
        );
        inputs
    }
    pub(super) fn source_path<'b>(&'b self, path: &'b Path, offset: usize) -> &'b Path {
        self.directories
            .get(path)
            .map_or(path, |p| p.at(offset).path.as_path())
    }
    pub(super) fn remap(&self, error: ModuleError) -> ModuleError {
        match self.directories.get(&error.file) {
            Some(p) => p.remap(error),
            None => error,
        }
    }
    pub(super) fn directory(&mut self, path: &Path) -> Result<Exports, ModuleError> {
        let (package, source) = Package::read(path, self.options)?;
        let prefix = if self.output.files.is_empty() {
            "0".to_owned()
        } else {
            format!("m{:032x}", cache::module_key(path))
        };
        let siblings = package
            .sources(&source)
            .map(|(file, source)| (file.to_owned(), sibling_exports(source, &prefix)))
            .collect();
        self.siblings.insert(path.to_owned(), siblings);
        self.directories.insert(path.to_owned(), package);
        self.visit(path, &source).map_err(|e| self.remap(e))
    }
    pub(super) fn publish_caches(&self) {
        for entry in &self.pending {
            let _ = entry.publish();
        }
    }

    pub(super) fn runtime_modules(&self, entry: &Path) -> HashSet<PathBuf> {
        let mut result = HashSet::new();
        let mut pending = vec![entry];
        while let Some(path) = pending.pop() {
            if result.insert(path.to_owned()) {
                if let Some(children) = self.runtime_edges.get(path) {
                    pending.extend(children.iter().map(PathBuf::as_path));
                }
            }
        }
        result
    }

    fn resolve(&self, file: &Path, request: &str) -> Result<PathBuf, (&'static str, String)> {
        let unresolved = || ("K4001", format!("cannot resolve module '{request}'"));
        let (name, member) = request.split_once('/').unwrap_or((request, ""));
        let package = self
            .options
            .packages
            .get(name)
            .map(Some)
            .or_else(|| self.package_roots.get(name).map(Option::as_ref));
        if let Some(package) = package {
            let root = package
                .and_then(|path| path.canonicalize().ok())
                .filter(|path| path.is_dir())
                .ok_or_else(|| {
                    (
                        "K4005",
                        format!("package '{name}' is not installed; run 'ky install'"),
                    )
                })?;
            let path = if member.is_empty() {
                let manifest = fs::read_to_string(root.join("kyna.toml"))
                    .ok()
                    .and_then(|text| text.parse::<toml::Table>().ok());
                let entry = manifest
                    .as_ref()
                    .and_then(|table| table.get("project"))
                    .and_then(|project| project.get("entry"))
                    .and_then(|entry| entry.as_str())
                    .filter(|entry| !entry.is_empty())
                    .ok_or_else(unresolved)?;
                root.join(entry)
            } else {
                root.join(member)
            };
            for candidate in
                std::iter::once(path.clone()).chain(["kyna", "ky"].map(|x| path.with_extension(x)))
            {
                let candidate = canonical(&candidate);
                if candidate.starts_with(&root)
                    && (candidate.is_file() || self.options.overlays.contains_key(&candidate))
                {
                    return Ok(candidate);
                }
            }
            return Err(unresolved());
        }
        let dir = if file.is_dir() {
            file
        } else {
            file.parent().unwrap_or(Path::new("."))
        };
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
                    return Ok(path);
                }
            }
        }
        if request == name
            && !request.is_empty()
            && !request.starts_with('-')
            && request != "."
            && request != ".."
            && request
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            && ![".kyna", ".ky", ".kyna.d", ".ky.d"]
                .iter()
                .any(|suffix| request.ends_with(suffix))
        {
            return Err((
                "K4001",
                format!("package '{name}' is not declared in [dependencies]"),
            ));
        }
        Err(unresolved())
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
            .map_err(|(code, message)| error(code, message))?;
        if let Some(exports) = self
            .siblings
            .get(file)
            .and_then(|members| members.get(&path))
        {
            return Ok(exports.clone());
        }
        self.dependencies
            .entry(file.to_owned())
            .or_default()
            .push(path.clone());
        if !import.types_only {
            self.runtime_edges
                .entry(file.to_owned())
                .or_default()
                .push(path.clone());
        }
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
        if path.is_dir() {
            return self.directory(&path);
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
        let prefix = if id == 0 {
            "0".to_owned()
        } else {
            format!("m{:032x}", cache::module_key(path))
        };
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
                        Imported::Namespace(alias) => {
                            bind(alias, Name::Namespace(dep, import.types_only))?
                        }
                        Imported::Named(pairs) => {
                            for (member, alias) in pairs {
                                let global = dep.get(member).ok_or_else(|| {
                                    err("K4004", format!("module does not export '{member}'"))
                                })?;
                                if import.types_only && !global.is_type {
                                    return Err(err(
                                        "KSEM1504",
                                        format!("'{member}' is a value, not a type"),
                                    ));
                                }
                                if global.symbol != format!("__ky_module_{prefix}_{alias}") {
                                    bind(alias, Name::Value(global.clone()))?;
                                }
                            }
                        }
                    }
                    skip.insert(import.start, import.end);
                    i = import.end;
                    continue;
                }
                "export" if depth == 0 => {
                    let type_list = tokens[i + 1].text == "type"
                        && tokens.get(i + 2).is_some_and(|t| t.text == "{");
                    if tokens[i + 1].text == "{" || type_list {
                        let (end, items) =
                            imports::export_list(&tokens, i + usize::from(type_list))
                                .map_err(|msg| err("K2000", msg))?;
                        explicit_exports.extend(items.into_iter().map(|t| (t, type_list)));
                        skip.insert(i, end);
                        i = end;
                        continue;
                    }
                    let default = tokens[i + 1].text == "default";
                    let decl = i + 1 + usize::from(default);
                    if !matches!(
                        tokens[decl].kind,
                        "fn" | "var" | "const" | "class" | "intf" | "type"
                    ) {
                        return Err(err(
                            "K2000",
                            "native modules support exported functions and bindings".into(),
                        ));
                    }
                    skip.insert(i, decl);
                }
                _ if depth == 0
                    && parens == 0
                    && matches!(t.kind, "fn" | "var" | "const" | "class" | "intf" | "type") =>
                {
                    let name = tokens[i + 1];
                    if name.kind == "identifier" {
                        let target = Export {
                            symbol: format!("__ky_module_{prefix}_{}", name.text),
                            is_type: matches!(t.kind, "intf" | "type" | "class"),
                        };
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
                        } else if i >= 2
                            && tokens[i - 1].text == "default"
                            && tokens[i - 2].text == "export"
                        {
                            if exports
                                .insert("default".to_owned(), target.clone())
                                .is_some()
                            {
                                return Err(issue(path, name, "K4003", "duplicate default export"));
                            }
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
        for (name, type_list) in explicit_exports {
            let Some(Name::Value(target)) = names.get(name.text) else {
                return Err(issue(
                    path,
                    name,
                    "K4004",
                    format!("cannot export unresolved binding '{}'", name.text),
                ));
            };
            if type_list && !target.is_type {
                return Err(issue(
                    path,
                    name,
                    "KSEM1504",
                    format!("'{}' is a value, not a type", name.text),
                ));
            }
            exports.insert(name.text.to_owned(), target.clone());
        }
        let stamp = cache::fingerprint(
            path,
            code,
            self.dependencies
                .get(path)
                .into_iter()
                .flatten()
                .map(|dep| self.stamps[dep]),
        );
        self.stamps.insert(path.to_owned(), stamp);
        let cache_path = if id != 0 && self.options.overlays.is_empty() {
            cache::cache_path(path)
        } else {
            None
        };
        if let Some(edits) = cache_path
            .as_deref()
            .and_then(|p| cache::read(p, stamp, tokens.len()))
        {
            let mut at = 0;
            for edit in edits {
                for token in &tokens[at..edit.at] {
                    self.output.token(id, *token, token.text);
                }
                if let Some(spelling) = edit.spelling {
                    self.output.token(id, tokens[edit.at], &spelling);
                }
                at = edit.next;
            }
            for token in &tokens[at..] {
                self.output.token(id, *token, token.text);
            }
            self.stack.pop();
            self.loaded.insert(path.to_owned(), exports.clone());
            return Ok(exports);
        }
        let locals = super::scopes::LocalNames::collect(&tokens, |name| names.contains_key(name));
        let mut edits = Vec::new();
        let mut delimiters = Vec::new();
        i = 0;
        while i < tokens.len() {
            let start = i;
            if let Some(&next) = skip.get(&i) {
                edits.push(Edit {
                    at: i,
                    next,
                    spelling: None,
                });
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
            let identifier =
                t.kind == "identifier" && !property && !label && !locals.contains(t.text, i);
            let bound = identifier && aliases.contains(t.text);
            match t.text {
                "(" | "[" | "{" => delimiters.push(t.text),
                ")" | "]" | "}" => {
                    delimiters.pop();
                }
                _ => (),
            }
            if identifier {
                if let Some(name) = names.get(t.text) {
                    spelling = match name {
                        Name::Value(name) => &name.symbol,
                        Name::Namespace(members, types_only) => {
                            let member = tokens
                                .get(i + 2)
                                .filter(|m| tokens[i + 1].text == "." && m.kind == "identifier")
                                .ok_or_else(|| {
                                    issue(path, t, "K4004", "expected an exported namespace member")
                                })?;
                            i += 2;
                            let exported = members.get(member.text).ok_or_else(|| {
                                issue(
                                    path,
                                    *member,
                                    if *types_only { "KSEM1505" } else { "K4004" },
                                    format!("module does not export '{}'", member.text),
                                )
                            })?;
                            if *types_only && !exported.is_type {
                                return Err(issue(
                                    path,
                                    *member,
                                    "KSEM1504",
                                    "namespace member is a value, not a type",
                                ));
                            }
                            &exported.symbol
                        }
                    }
                }
            }
            if bound && before != Some(":") && tokens.get(i + 1).is_some_and(|t| t.text == "=") {
                return Err(issue(
                    path,
                    t,
                    "K4003",
                    "cannot assign to an imported binding",
                ));
            }
            if spelling != t.text || start != i {
                edits.push(Edit {
                    at: start,
                    next: i + 1,
                    spelling: Some(spelling.to_owned()),
                });
            }
            self.output.token(id, t, spelling);
            i += 1;
        }
        if let Some(path) = cache_path {
            self.pending.push(Pending::new(path, stamp, edits));
        }
        self.stack.pop();
        self.loaded.insert(path.to_owned(), exports.clone());
        Ok(exports)
    }
}

/// Register sibling exports before resolving package imports. All files share one namespace.
fn sibling_exports(source: &str, prefix: &str) -> Exports {
    let tokens = tokenize(source);
    let mut exports = Exports::new();
    let mut declarations = Exports::new();
    let mut lists = Vec::new();
    let mut depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if t.text == "{" {
            depth += 1;
            continue;
        }
        if t.text == "}" {
            depth = depth.saturating_sub(1);
            continue;
        }
        if depth != 0 {
            continue;
        }
        if t.text == "export" && tokens.get(i + 1).is_some_and(|n| n.text == "{") {
            if let Ok((_, items)) = imports::export_list(&tokens, i) {
                lists.extend(items.into_iter().map(|x| x.text));
            }
        }
        if matches!(t.kind, "fn" | "var" | "const" | "class" | "intf" | "type") {
            let Some(name) = tokens.get(i + 1).filter(|name| name.kind == "identifier") else {
                continue;
            };
            let target = Export {
                symbol: format!("__ky_module_{prefix}_{}", name.text),
                is_type: matches!(t.kind, "intf" | "type" | "class"),
            };
            declarations.insert(name.text.to_string(), target.clone());
            let default =
                i >= 2 && tokens[i - 2].text == "export" && tokens[i - 1].text == "default";
            if default || i > 0 && tokens[i - 1].text == "export" {
                exports.insert(name.text.to_owned(), target.clone());
            }
            if default {
                exports.insert("default".into(), target);
            }
        }
    }
    for key in lists {
        if let Some(symbol) = declarations.get(key) {
            exports.insert(key.to_owned(), symbol.clone());
        }
    }
    exports
}
