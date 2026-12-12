//! Checked operations, resolved bindings and control flow for native code generation.
mod builtins;
mod declarations;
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
    DynamicBinary(BinaryOp, Box<Expr>, Box<Expr>),
    Function(usize),
    SelfClosure,
    Closure(Box<Function>, Vec<(usize, usize)>),
    Invoke(Box<Expr>, Vec<Expr>),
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
mod tests {
    use super::*;

    #[test]
    fn typed_array_mutators_require_the_element_type() {
        for expression in [
            "push(items, \"text\")",
            "enqueue(items, \"text\")",
            "items.push(\"text\")",
            "items.setAt(0, \"text\")",
        ] {
            let source = format!("var items: array<int> = []; {expression};");
            assert_eq!(parse(&source).unwrap_err().code, "KSEM1505", "{expression}");
        }
        parse("var items: array<int> = []; push(items, 1); items.setAt(0, 2);").unwrap();
    }

    #[test]
    fn resolves_calls_and_parameters_and_binding_slots() {
        let p = parse("print(f(3, 4)); fn f(x: int, y: int): int { var z = x + y * 2; return z; }")
            .unwrap();
        let [Stmt::Site(_), Stmt::Print(values)] = p.body.as_slice() else {
            panic!("unexpected module body: {:?}", p.body);
        };
        assert!(matches!(values.as_slice(), [Expr::At(_, call)]
            if matches!(&**call, Expr::Call(0, args) if args.len() == 2)));
        let [Stmt::Site(_), Stmt::Let(2, Expr::At(_, sum)), Stmt::Site(_), Stmt::Return(Expr::Local(2))] =
            p.functions[0].body.as_slice()
        else {
            panic!("unexpected function body: {:?}", p.functions[0].body);
        };
        assert!(
            matches!(&**sum, Expr::Add(x, product) if matches!(**x, Expr::Local(0))
            && matches!(&**product, Expr::At(_, op) if matches!(&**op, Expr::Mul(_, _))))
        );
    }

    #[test]
    fn checks_returns_across_branches() {
        for source in [
            "fn f(n: int): int { if (n == 0) { return 1; } else { return 2; } }",
            "fn f(n: int): int { if (n > 0) { return n; } return 0; }",
            "fn f(n: int): int { if (n > 0) {return 1;} else if (n == 0) {return 0;} else {return -1;} }",
        ] { parse(source).unwrap(); }
        for source in [
            "fn f(n: int): int { if (n == 0) { return 1; } }",
            "fn f(n: int): int { if (n > 0) { if (n > 1) {return 1;} } else {return 0;} }",
        ] {
            assert!(parse(source).unwrap_err().message.contains("every path"));
        }
    }

    #[test]
    fn checks_types_and_lexical_scope_inside_branches() {
        parse(r#"const n = 4; if (n > 1 && true) { const n: bool = false; print("nested", n); } print(n);"#).unwrap();
        for source in [
            "if (1) {}",
            "if (true) { const x = 8; } print(x);",
            "const b: bool = false; print(1 + b);",
            "fn f(): int { return 1 / 2; }",
            "const x: int = 4 / 2;",
            "const b = false; if (true && 1) {}",
            "fn f(x: int): int { return x; } f(true);",
        ] {
            assert!(parse(source).is_err(), "accepted {source}");
        }
    }

    #[test]
    fn diagnoses_deeply_nested_control_flow() {
        let source = "if (true) {".repeat(4096) + &"}".repeat(4096);
        assert!(parse(&source).unwrap_err().message.contains("nesting"));
    }

    #[test]
    fn resolves_typed_forward_functions_and_enforces_mutability() {
        parse(
            r#"fn message(n: int): str { return wrap("v" + n); }
                fn wrap(value: str): str {return "[" + value + "]";}
                var label = message(3); label = "new";"#,
        )
        .unwrap();
        for src in [
            "const a=1; a=2;",
            "fn f(x: int): void { x=2; }",
            "var a: int=1; a=false;",
            "fn f(x:str): int {return 1;} f(true);",
            "outer: loop(;;) { continue missing; }",
            "break;",
        ] {
            assert!(parse(src).is_err(), "accepted {src}");
        }
    }

    #[test]
    fn tracks_nested_captures_and_enclosing_loop_jumps() {
        let program = parse(
            "fn factory(n:int):any { var x=n; fn next():int { x=x+1; return x; } return next; }",
        )
        .unwrap();
        let factory = &program.functions[0];
        let local = factory
            .body
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::Let(slot, Expr::Local(0)) => Some(slot),
                _ => None,
            })
            .expect("factory initializes x from its parameter");
        assert!(factory.cells.contains(local));
        parse("outer: loop(var i=0; i<3; i=i+1) { while(true) { continue outer; } }").unwrap();
        assert!(parse("fn f():void {loop(;;){fn nested():void {break;} }}").is_err());
    }

    #[test]
    fn checks_class_field_contracts_and_visibility() {
        parse("class A {public n:int; public fn f():int{return self.n;}} class B extends A {} fn get(a:A):int {return a.f();} get(new B());").unwrap();
        for source in [
            "class A {private n:int;} const a=new A(); print(a.n);",
            "class A {public n:int;} const a=new A(); a.n=false;",
            "class A {public fn f():int{return 1;}} const a=new A(); a.f=1;",
            "intf Named{name:str;} class A implements Named { public name:int; }",
        ] {
            assert!(parse(source).is_err(), "accepted {source}");
        }
    }

    #[test]
    fn preserves_typed_array_and_function_contracts() {
        parse("var nums:array<int> = [1]; nums.push(2).reverse().setAt(1,3);").unwrap();
        assert!(parse("var nums=[1]; nums.reverse().push(false);").is_err());
        assert!(parse("var nums=[1]; nums.setAt(0,false);").is_err());
        parse("type Count = int; fn plus(x: Count): int {return x+1;} var f: fn(int):int = plus; var nums:array<int> = [1,2]; nums[1]=f(nums[0]);").unwrap();
        parse("var numValue:num=2; numValue=2.5; const c:char='x'; const s:string=\"abc\";")
            .unwrap();
        parse("type Either = int | str; var value: Either=1; value=\"ok\";").unwrap();
        for source in [
            "var a:array<int> = [1]; a[0]=false;",
            "fn f(x:int):int {return x;} var call:fn(str):int = f;",
            "fn f(x:int):int {return x;} var call:fn(int):int = f; call(false);",
            "type A=B; type B=A;",
            "type Either = int|str; const bad:Either = true;",
        ] {
            assert!(parse(source).is_err(), "accepted {source}");
        }
    }

    #[test]
    fn accepts_minimum_integer_and_comments() {
        let p = parse("/* π */\r\n# comment\nset min = -9223372036854775808; // min\n").unwrap();
        assert!(matches!(
            p.body.as_slice(),
            [Stmt::Site(_), Stmt::DefineGlobal(0, Expr::BoxValue(v))] if matches!(**v, Expr::Int(i64::MIN))
        ));
        assert!(parse("print(9223372036854775808);").is_err());
    }

    #[test]
    fn rejects_excessive_nesting_and_left_associated_trees() {
        for expression in [
            "(".repeat(4096) + "1" + &")".repeat(4096),
            "1+".repeat(4096) + "1",
        ] {
            let err = parse(&format!("print({expression});")).unwrap_err();
            assert!(err.message.contains("exceeds"));
        }
    }

    #[test]
    fn diagnoses_invalid_calls_spans_and_types() {
        let err = parse("# π\r\nprint(bad(1));").unwrap_err();
        assert_eq!((err.line, err.column), (2, 7));
        assert_eq!(err.end - err.start, 3);
        for src in [
            "fn f(x: int): int { return x; } f();",
            "var a: bool = 1;",
            "print(missing);",
            "fn f(): int {}",
            "var x = 1; x();",
            "var while = 1;",
            "return 1;",
            "var a = 1; var a = 2;",
            "fn f(x: int, x: int): int { return x; }",
            "fn f(): int { return 1; } fn f(): int {return 2;}",
        ] {
            assert!(parse(src).is_err(), "accepted {src}");
        }
    }
}
