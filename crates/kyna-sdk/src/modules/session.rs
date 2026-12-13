//! Append each linked submission after the existing globals, even when it
//! introduces new dependencies. Old closures keep their original slot numbers.
use super::{canonical, loader::Links, package, Loader, ModuleError, ModuleOptions};
use kyna_compiler::{Session, SubmissionError};
use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub enum ModuleSessionError {
    Check(ModuleError),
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
    session: Session,
    links: Links,
    // Statements from a type-only import wait for the first runtime edge.
    deferred: HashMap<usize, PathBuf>,
}

impl ModuleSession {
    pub fn new(entry: &Path, options: ModuleOptions) -> Self {
        Self {
            entry: canonical(entry),
            options,
            session: Session::default(),
            links: Links::default(),
            deferred: HashMap::new(),
        }
    }

    /// Resolve a standalone snippet against the same project as this session.
    pub fn check(&self, input: &str) -> Result<super::ModuleProgram, ModuleError> {
        super::ModuleProgram::check(&self.entry, input, &self.options)
    }

    /// Discard all bindings and cached modules while retaining search paths.
    pub fn reset(&mut self) {
        self.session = Session::default();
        self.links = Links::default();
        self.deferred.clear();
    }

    pub fn submit(&mut self, input: &str) -> Result<(), ModuleSessionError> {
        let mut loader = Loader::new(&self.options);
        loader
            .submission(&self.entry, input, &self.links)
            .map_err(ModuleSessionError::Check)?;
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
        if let Err(SubmissionError::Check(d)) = result {
            return Err(ModuleSessionError::Check(
                loader.remap(loader.output.map(d)),
            ));
        }
        // The evaluator keeps checked declarations and any completed effects
        // when runtime code throws. Match its commit point for the module graph.
        self.deferred.retain(|_, path| !runtime.contains(path));
        loader.publish_caches();
        self.links = loader.links;
        match result {
            Err(SubmissionError::Runtime(message)) => Err(ModuleSessionError::Runtime(message)),
            _ => Ok(()),
        }
    }
}
