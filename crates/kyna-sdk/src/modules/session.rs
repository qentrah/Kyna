//! Append each linked submission after the existing globals, even when it
//! introduces new dependencies. Old closures keep their original slot numbers.
use super::{canonical, loader::Links, package, Loader, ModuleOptions, ModuleReport};
use kyna_compiler::{Session, SubmissionError};
use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum ModuleSessionError {
    Check(ModuleReport),
    Runtime(String),
}

impl fmt::Display for ModuleSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Check(error) => write!(f, "{error}"),
            Self::Runtime(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for ModuleSessionError {}

/// A persistent evaluator with the same module search rules as ModuleProgram.
/// Use a virtual entry path inside the directory where local names should resolve.
pub struct ModuleSession {
    entry: PathBuf,
    options: ModuleOptions,
    packages: HashMap<String, Option<PathBuf>>,
    session: Session,
    linked: bool,
    dependency_source: String,
    links: Links,
    // Statements from a type-only import wait for the first runtime edge.
    deferred: HashMap<usize, PathBuf>,
}

impl ModuleSession {
    pub fn new(entry: &Path, options: ModuleOptions) -> Self {
        Self {
            entry: canonical(entry),
            options,
            packages: HashMap::new(),
            session: Session::default(),
            linked: false,
            dependency_source: String::new(),
            links: Links::default(),
            deferred: HashMap::new(),
        }
    }

    pub fn with_packages(mut self, packages: HashMap<String, Option<PathBuf>>) -> Self {
        self.packages = packages;
        self
    }
    /// Resolve a standalone snippet against the same project as this session.
    pub fn check(&self, input: &str) -> Result<super::ModuleProgram, super::ModuleError> {
        super::ModuleProgram::check_with_package_roots(
            &self.entry,
            input,
            &self.options,
            &self.packages,
        )
    }

    /// Discard all bindings and cached modules while retaining search paths.
    pub fn reset(&mut self) {
        self.session = Session::default();
        self.links = Links::default();
        self.linked = false;
        self.dependency_source.clear();
        self.deferred.clear();
    }

    pub fn submit(&mut self, input: &str) -> Result<(), ModuleSessionError> {
        let mut loader = Loader::new(&self.options, &self.packages);
        let tokens = crate::tokenize(input);
        // Preserve original positions and skip module linking on ordinary prompts.
        if !self.linked
            && !tokens
                .iter()
                .enumerate()
                .any(|(i, t)| super::imports::starts(&tokens, i) || t.kind == "export")
        {
            return self
                .session
                .submit_linked(input, true, None, |_, _| true)
                .map_err(|e| match e {
                    SubmissionError::Check(d) => ModuleSessionError::Check(ModuleReport {
                        file: self.entry.clone(),
                        code: d.code,
                        end_line: d.line,
                        end_column: d.column + d.end.saturating_sub(d.start),
                        diagnostic: Box::new(d),
                    }),
                    SubmissionError::Runtime(message) | SubmissionError::History(message) => {
                        ModuleSessionError::Runtime(message)
                    }
                });
        }
        let terminated;
        let input = if tokens
            .first()
            .is_some_and(|t| matches!(t.text, "include" | "import" | "use"))
            && !tokens.iter().any(|t| t.text == ";")
        {
            terminated = format!("{input}\n;");
            &terminated
        } else {
            input
        };
        loader
            .submission(&self.entry, input, &self.links)
            .map_err(ModuleSessionError::Check)?;
        // Check dependencies without prompt globals in scope. Existing module
        // definitions participate in checking but never run a second time.
        let split = loader.output.dependency_end();
        let dependency = &loader.output.code[..split];
        if !dependency.trim().is_empty() {
            let mut source = self.dependency_source.clone();
            source.push_str(dependency);
            let base = self.dependency_source.len();
            kyna_compiler::compile_report(&source).map_err(|mut d| {
                d.start = d.start.saturating_sub(base).min(split.saturating_sub(1));
                d.end = d.end.saturating_sub(base).min(split);
                if let Some(origin) = &mut d.binding_origin {
                    origin.start = origin.start.saturating_sub(base);
                    origin.end = origin.end.saturating_sub(base);
                }
                ModuleSessionError::Check(loader.remap(loader.output.map(d)))
            })?;
        }
        let runtime = loader.runtime_modules(&self.entry);
        let deferred_from = self
            .deferred
            .iter()
            .filter_map(|(&at, path)| runtime.contains(path).then_some(at))
            .min();
        let result = self.session.submit_linked(
            &loader.output.code,
            loader.output.has_entry_code(),
            deferred_from,
            |at, start| {
                if at < start {
                    return self
                        .deferred
                        .get(&at)
                        .is_some_and(|path| runtime.contains(path));
                }
                let (path, offset) = loader.output.module_at(at - start);
                if package::declaration(loader.source_path(path, offset)) {
                    return false;
                }
                if !runtime.contains(path) {
                    self.deferred.insert(at, path.to_owned());
                    return false;
                }
                true
            },
        );
        if let Err(SubmissionError::History(message)) = result {
            return Err(ModuleSessionError::Runtime(message));
        }
        if let Err(SubmissionError::Check(d)) = result {
            return Err(ModuleSessionError::Check(
                loader.remap(loader.output.map(d)),
            ));
        }
        // The evaluator keeps checked declarations and any completed effects
        // when runtime code throws. Match its commit point for the module graph.
        self.deferred.retain(|_, path| !runtime.contains(path));
        loader.publish_caches();
        self.linked = true;
        self.dependency_source.push_str(dependency);
        self.links = loader.links;
        match result {
            Err(SubmissionError::Runtime(message)) => Err(ModuleSessionError::Runtime(message)),
            _ => Ok(()),
        }
    }
}
