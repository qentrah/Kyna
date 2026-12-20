//! Checked operations, resolved bindings and control flow for native code generation.
mod builtins;
mod declarations;
mod enums;
mod expressions;
pub use declarations::Declaration;
mod loops;
pub(crate) use builtins::bundled_namespace;
pub use builtins::Builtin;
pub use scope::Type;
mod branches;
mod classes;
mod closures;
mod contracts;
mod decoded;
mod flow;
mod generics;
mod inspection;
mod interfaces;
pub(crate) use inspection::display_name;
pub use inspection::IdentifierType;
mod intern;
mod lexer;
mod literals;
mod parser;
mod scope;

use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub primary: crate::Diagnostic,
    pub binding_origin: Option<Box<SourceLocation>>,
}

impl From<crate::Diagnostic> for Diagnostic {
    fn from(primary: crate::Diagnostic) -> Self {
        Self {
            primary,
            binding_origin: None,
        }
    }
}

impl std::ops::Deref for Diagnostic {
    type Target = crate::Diagnostic;

    fn deref(&self) -> &Self::Target {
        &self.primary
    }
}

impl std::ops::DerefMut for Diagnostic {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.primary
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.primary.fmt(f)?;
        if let Some(origin) = &self.binding_origin {
            f.write_str(&binding_note(origin))?;
        }
        Ok(())
    }
}

fn binding_note(origin: &SourceLocation) -> String {
    let location = format!("{}:{}", origin.line, origin.column);
    if origin.file.is_empty() {
        format!("\n  {location}: binding initialized here")
    } else {
        format!("\n  {}:{location}: binding initialized here", origin.file)
    }
}

impl std::error::Error for Diagnostic {}

impl Diagnostic {
    /// Keep the related location as text for callers of the original diagnostic API.
    pub fn into_primary(mut self) -> crate::Diagnostic {
        if let Some(origin) = self.binding_origin {
            self.primary.message.push_str(&binding_note(&origin));
        }
        self.primary
    }

    fn with_code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLocation {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Copy, Clone)]
pub struct PrivateBinding {
    pub ty: Type,
    pub fixed_function: Option<usize>,
}

#[derive(Debug)]
pub struct Program {
    pub(crate) linked: bool,
    pub(crate) identifiers: Vec<IdentifierType>,
    pub(crate) array_elements: Vec<Type>,
    pub sites: Vec<SourceLocation>,
    pub body_offsets: Vec<usize>,
    pub private_scalars: std::collections::BTreeMap<usize, PrivateBinding>,
    pub declarations: Vec<Declaration>,
    pub cells: std::collections::BTreeSet<usize>,
    pub functions: Vec<Function>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub cells: std::collections::BTreeSet<usize>,
    pub params: Vec<Type>,
    pub result: Type,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Site(usize),
    Let(usize, Expr),
    LetScalarArray(usize, Type, Vec<Expr>),
    DefineGlobal(usize, Expr),
    AssignGlobal(usize, Expr),
    Assign(usize, Expr),
    Loop {
        id: usize,
        condition: Option<Expr>,
        step: Option<Box<Stmt>>,
        body: Vec<Stmt>,
    },
    Block(Vec<Stmt>),
    Break(usize),
    Continue(usize),
    Return(Expr),
    ReturnVoid,
    Throw(Expr),
    Try {
        body: Vec<Stmt>,
        catch: Option<(usize, Vec<Stmt>)>,
        finally: Vec<Stmt>,
    },
    SetIndex(Expr, Expr, Expr, bool, Option<Type>),
    SetMember(Expr, String, Expr),
    Print(Vec<Expr>),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    Eval(Expr),
}

#[derive(Debug, Clone)]
pub enum Expr {
    At(usize, Box<Expr>),
    Int(i64),
    Uint(u64),
    Char(char),
    Global(usize),
    Block(Vec<Stmt>, Box<Expr>),
    Float(f64),
    Null,
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    Instance(String, Vec<(String, Expr)>, Vec<(String, usize)>),
    Index(Box<Expr>, Box<Expr>, bool),
    Member(Box<Expr>, String),
    OptionalMember(Box<Expr>, String),
    BoxValue(Box<Expr>),
    UnboxValue(Type, Box<Expr>),
    CheckUnion(Vec<String>, Box<Expr>),
    DynamicBinary(BinaryOp, Box<Expr>, Box<Expr>),
    Function(usize),
    SelfClosure,
    Closure(Box<Function>, Vec<(usize, usize)>),
    Invoke(Box<Expr>, Vec<Expr>),
    Defer(Box<Expr>, Vec<Expr>),
    FloatAdd(Box<Expr>, Box<Expr>),
    FloatSub(Box<Expr>, Box<Expr>),
    FloatMul(Box<Expr>, Box<Expr>),
    Rem(Box<Expr>, Box<Expr>),
    Concat(Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    Builtin(Builtin, Vec<Expr>),
    Bool(bool),
    Text(String),
    Compare(Comparison, Box<Expr>, Box<Expr>, IntegerComparison),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    ToFloat(Box<Expr>),
    Local(usize),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Call(usize, Vec<Expr>),
    ArgInt(Box<Expr>),
}

#[derive(Debug, Copy, Clone)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Compare(Comparison),
}

#[derive(Debug, Copy, Clone)]
pub enum IntegerComparison {
    BothIntegers,
    Other,
}

#[derive(Debug, Copy, Clone)]
pub enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

pub fn parse(source: &str) -> Result<Program, Diagnostic> {
    parse_with_hosts(source, &[])
}

pub(crate) fn parse_with_hosts(
    source: &str,
    hosts: &[crate::host::HostFunction],
) -> Result<Program, Diagnostic> {
    parser::program(lexer::scan(source)?, hosts, &[], false)
}

pub(crate) fn inspect(source: &str, file_starts: &[usize]) -> Result<Program, Diagnostic> {
    parser::program(lexer::scan(source)?, &[], file_starts, true)
}
pub(crate) fn parse_linked(source: &str, file_starts: &[usize]) -> Result<Program, Diagnostic> {
    parser::program(lexer::scan(source)?, &[], file_starts, false)
}

pub(crate) fn host_name_allowed(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !parser::is_keyword(name)
        && !matches!(name, "print" | "log" | "argInt")
        && builtins::signature(name, 0).is_none()
}

#[cfg(test)]
mod tests;
