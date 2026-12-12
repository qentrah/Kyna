use super::{
    cache::{self, Edit, Pending},
    imports::{self, Import, Imported},
    issue,
    package::{Package, Part},
    resolution,
    source_map::Sources,
    ModuleOptions, ModuleReport,
};
use crate::{tokenize, SourceToken};
use kyna_compiler::source::bundled_import;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(super) struct Export {
    symbol: String,
    is_type: bool,
}
type Exports = HashMap<String, Export>;
#[derive(Clone)]
enum Name {
    Value(Export),
    Namespace(Exports, bool),
}
#[derive(Clone, Default)]
pub(super) struct Links {
    names: HashMap<String, Name>,
    aliases: HashSet<String>,
    stamps: HashMap<PathBuf, [u8; 32]>,
    runtime_edges: HashMap<PathBuf, Vec<PathBuf>>,
    loaded: HashMap<PathBuf, Exports>,
}
pub(super) struct Loader<'a> {
    pub(super) links: Links,
    interactive: bool,
    options: &'a ModuleOptions,
    package_roots: &'a HashMap<String, Option<PathBuf>>,
    stack: Vec<PathBuf>,
    directories: HashMap<PathBuf, Package>,
    siblings: HashMap<PathBuf, HashMap<PathBuf, Exports>>,
    dependencies: HashMap<PathBuf, Vec<PathBuf>>,
    pending: Vec<Pending>,
    pub(super) output: Sources,
}

impl<'a> Loader<'a> {
    pub(super) fn new(
        options: &'a ModuleOptions,
        package_roots: &'a HashMap<String, Option<PathBuf>>,
    ) -> Self {
        Self {
            links: Links::default(),
            interactive: false,
            options,
            package_roots,
            stack: Vec::new(),
            directories: HashMap::new(),
            siblings: HashMap::new(),
            dependencies: HashMap::new(),
            pending: Vec::new(),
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
    pub(super) fn map_location(&self, site: &mut kyna_compiler::SourceLocation) {
        let path = self.output.map_location(site);
        if let Some(package) = self.directories.get(path) {
            package.remap_location(site);
        } else {
            site.file = path.to_string_lossy().into_owned();
        }
    }

    pub(super) fn remap(&self, mut error: ModuleReport) -> ModuleReport {
        if let Some(binding) = &mut error.diagnostic.binding_origin {
            if let Some(package) = self.directories.get(Path::new(&binding.file)) {
                package.remap_location(binding);
            }
        }
        match self.directories.get(&error.file) {
            Some(p) => p.remap(error),
            None => error,
        }
    }
    pub(super) fn directory(&mut self, path: &Path) -> Result<Exports, ModuleReport> {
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
        self.visit(path, &source, &tokenize(&source))
            .map_err(|e| self.remap(e))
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
                if let Some(children) = self.links.runtime_edges.get(path) {
                    pending.extend(children.iter().map(PathBuf::as_path));
                }
            }
        }
        result
    }

    fn dependency(
        &mut self,
        file: &Path,
        token: SourceToken<'_>,
        import: &Import<'_>,
    ) -> Result<Exports, ModuleReport> {
        let error = |code, message| issue(file, token, code, message);
        let path = resolution::resolve(
            self.source_path(file, import.path.offset),
            import.request(),
            self.options,
            self.package_roots,
        )
        .map_err(|(code, message)| issue(file, import.path, code, message))?;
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
            self.links
                .runtime_edges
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
                    format!(
                        "use of internal package '{}' is not allowed",
                        import.request()
                    ),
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
        if let Some(exports) = self.links.loaded.get(&path) {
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
        self.visit(&path, &code, &tokenize(&code))
    }

    pub(super) fn submission(
        &mut self,
        path: &Path,
        code: &str,
        prior: &Links,
    ) -> Result<(), ModuleReport> {
        self.links = prior.clone();
        self.interactive = true;
        let tokens = tokenize(code);
        self.visit(path, code, &tokens)?;
        Ok(())
    }

    pub(super) fn visit(
        &mut self,
        path: &Path,
        code: &str,
        tokens: &[SourceToken<'_>],
    ) -> Result<Exports, ModuleReport> {
        let id = self.output.files.len();
        self.output.files.push(path.to_owned());
        self.stack.push(path.to_owned());
        let prefix = if id == 0 {
            "0".to_owned()
        } else {
            format!("m{:032x}", cache::module_key(path))
        };
        let session = self.interactive && id == 0;
        let (mut names, mut aliases) = if session {
            (
                std::mem::take(&mut self.links.names),
                std::mem::take(&mut self.links.aliases),
            )
        } else {
            (HashMap::new(), HashSet::new())
        };
        let mut exports = Exports::new();
        let mut explicit_exports = Vec::new();
        let mut first_assignments = Vec::new();
        let mut bundled = BTreeMap::new();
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
                "use" if depth == 0 && parens == 0 => {
                    let parsed = bundled_import(tokens, i).map_err(|d| {
                        let at = tokens.partition_point(|t| t.offset < d.start);
                        issue(path, tokens[at], d.code, d.primary.message)
                    })?;
                    if let Some(import) = parsed {
                        let alias = import.alias;
                        if alias.text.starts_with("__ky_module_") {
                            return Err(issue(
                                path,
                                alias,
                                "KNATIVE1000",
                                "reserved native module identifier",
                            ));
                        }
                        let end = import.end;
                        bundled.insert(i, import);
                        i = end;
                        continue;
                    }
                }
                _ if depth == 0 && parens == 0 && imports::starts(tokens, i) => {
                    let import = imports::parse(tokens, i).map_err(|msg| err("K2000", msg))?;
                    if t.text == "include"
                        && import.path.kind == "identifier"
                        && kyna_compiler::source::bundled_namespace(import.request())
                    {
                        let Imported::Namespace(alias) = import.names else {
                            unreachable!()
                        };
                        if names
                            .insert(
                                alias.into(),
                                Name::Value(Export {
                                    symbol: import.request().into(),
                                    is_type: false,
                                }),
                            )
                            .is_some()
                        {
                            return Err(err(
                                "K4003",
                                format!("duplicate import binding '{alias}'"),
                            ));
                        }
                        aliases.insert(alias.to_owned());
                        skip.insert(import.start, import.end);
                        i = import.end;
                        continue;
                    }
                    let dep = self.dependency(path, t, &import)?;
                    let mut bind = |local: &str, target: Name| -> Result<(), ModuleReport> {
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
                        let (end, items) = imports::export_list(tokens, i + usize::from(type_list))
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
                            symbol: if session {
                                name.text.to_owned()
                            } else {
                                format!("__ky_module_{prefix}_{}", name.text)
                            },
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
                _ if depth == 0 && parens == 0 && binding_start(tokens, i) => {
                    first_assignments.push((t, tokens[i + 1].text == ":"));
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
        // Ordinary names are rewritten below. Check for collisions before their
        // original spellings disappear from the linked source.
        for import in bundled.values() {
            let alias = import.alias;
            if names.contains_key(alias.text) {
                return Err(issue(
                    path,
                    alias,
                    "K4003",
                    format!("duplicate import binding '{}'", alias.text),
                ));
            }
        }
        for (name, annotated) in first_assignments {
            let alias = aliases.contains(name.text)
                || bundled
                    .values()
                    .any(|import| import.alias.text == name.text);
            if alias {
                if annotated {
                    return Err(issue(
                        path,
                        name,
                        "K4003",
                        format!("duplicate module binding '{}'", name.text),
                    ));
                }
                // Leave writes to imports for the regular import diagnostics.
                continue;
            }
            names.entry(name.text.into()).or_insert_with(|| {
                Name::Value(Export {
                    symbol: if session {
                        name.text.to_owned()
                    } else {
                        format!("__ky_module_{prefix}_{}", name.text)
                    },
                    is_type: false,
                })
            });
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
                .map(|dep| self.links.stamps[dep]),
        );
        self.links.stamps.insert(path.to_owned(), stamp);
        let cache_path = if id != 0 && self.options.overlays.is_empty() {
            cache::cache_path(path)
        } else {
            None
        };
        let first_origin = self.output.origin_count();
        let parts: &[Part] = self.directories.get(path).map_or(&[], |p| &p.parts);
        let file_offsets = || std::iter::once(0).chain(parts.iter().skip(1).map(|p| p.start));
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
                    self.output.token(id, tokens[edit.next - 1], &spelling);
                }
                at = edit.next;
            }
            for token in &tokens[at..] {
                self.output.token(id, *token, token.text);
            }
            self.output.mark_files(first_origin, file_offsets());
            self.stack.pop();
            self.links.loaded.insert(path.to_owned(), exports.clone());
            return Ok(exports);
        }
        let locals = super::scopes::LocalNames::collect(tokens, |name| names.contains_key(name));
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
            if let Some(import) = bundled.get(&i) {
                for token in &tokens[i..import.end] {
                    self.output.token(id, *token, token.text);
                }
                i = import.end;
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
                        .is_some_and(|t| matches!(t.kind, "loop" | "while")));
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
            self.output.token(id, tokens[i], spelling);
            i += 1;
        }
        self.output.mark_files(first_origin, file_offsets());
        if let Some(path) = cache_path {
            self.pending.push(Pending::new(path, stamp, edits));
        }
        if session {
            self.links.names = names;
            self.links.aliases = aliases;
        }
        self.stack.pop();
        self.links.loaded.insert(path.to_owned(), exports.clone());
        Ok(exports)
    }
}

fn binding_start(tokens: &[SourceToken<'_>], i: usize) -> bool {
    tokens[i].kind == "identifier"
        && (i == 0 || matches!(tokens[i - 1].text, ";" | "}"))
        && (tokens[i + 1].text == "="
            || tokens[i + 1].text == ":"
                && tokens
                    .get(i + 2)
                    .is_some_and(|t| !matches!(t.kind, "loop" | "while")))
}

/// Register sibling exports before resolving package imports. All files share one namespace.
fn sibling_exports(source: &str, prefix: &str) -> Exports {
    let tokens = tokenize(source);
    let mut exports = Exports::new();
    let mut declarations = Exports::new();
    let mut lists = Vec::new();
    let mut depth = 0usize;
    let mut parens = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        if t.text == "{" {
            depth += 1;
            continue;
        }
        if t.text == "}" {
            depth = depth.saturating_sub(1);
            continue;
        }
        match t.text {
            "(" | "[" => parens += 1,
            ")" | "]" => parens = parens.saturating_sub(1),
            _ => {}
        }
        if depth != 0 {
            continue;
        }
        if t.text == "export" && tokens.get(i + 1).is_some_and(|n| n.text == "{") {
            if let Ok((_, items)) = imports::export_list(&tokens, i) {
                lists.extend(items.into_iter().map(|x| x.text));
            }
        }
        if parens == 0 && binding_start(&tokens, i) {
            declarations
                .entry(t.text.to_owned())
                .or_insert_with(|| Export {
                    symbol: format!("__ky_module_{prefix}_{}", t.text),
                    is_type: false,
                });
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
