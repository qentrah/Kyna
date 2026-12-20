use super::lexer::Token;
use super::Diagnostic;
use std::collections::HashMap;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum Type {
    Int,
    Narrow(Width),
    U64,
    F32,
    Bytes,
    Float,
    Bool,
    Text,
    Void,
    Null,
    Any,
    Array,
    Object,
    Record(usize),
    Optional(Scalar),
    Class(usize),
    Enum(usize),
    Char,
    Num,
    Func(usize),
    List(usize),
    Union(usize),
    Parameter(usize),
    Future(usize),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Scalar {
    Int,
    Float,
    Bool,
    Text,
    Array,
    Object,
    Char,
    Num,
}

impl Scalar {
    pub(super) fn base(self) -> Type {
        match self {
            Self::Int => Type::Int,
            Self::Float => Type::Float,
            Self::Bool => Type::Bool,
            Self::Text => Type::Text,
            Self::Array => Type::Array,
            Self::Object => Type::Object,
            Self::Char => Type::Char,
            Self::Num => Type::Num,
        }
    }
    pub(super) fn accepts(self, actual: Type) -> bool {
        actual == Type::Null
            || actual.scalar() == Some(self)
            || self == Self::Num
                && (actual.numeric() || matches!(actual, Type::Optional(Self::Int | Self::Float)))
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Width {
    pub signed: bool,
    pub bits: u8,
}
impl Width {
    pub fn parse(word: &str) -> Option<Self> {
        let (signed, bits) = match word {
            "i8" => (true, 8),
            "i16" => (true, 16),
            "i32" => (true, 32),
            "u8" | "byte" => (false, 8),
            "u16" => (false, 16),
            "u32" => (false, 32),
            _ => return None,
        };
        Some(Self { signed, bits })
    }
    pub fn range(self) -> std::ops::RangeInclusive<i64> {
        let limit = 1i64 << (self.bits - u8::from(self.signed));
        (if self.signed { -limit } else { 0 })..=limit - 1
    }
    pub fn contains(self, other: Self) -> bool {
        self.range().contains(other.range().start()) && self.range().contains(other.range().end())
    }
}

impl Type {
    pub fn scalar(self) -> Option<Scalar> {
        match self {
            Self::Char => Some(Scalar::Char),
            Self::Num => Some(Scalar::Num),
            Self::Int => Some(Scalar::Int),
            Self::Float => Some(Scalar::Float),
            Self::Bool => Some(Scalar::Bool),
            Self::Text => Some(Scalar::Text),
            Self::Array => Some(Scalar::Array),
            Self::Object => Some(Scalar::Object),
            _ => None,
        }
    }
    pub(super) fn dynamic(self) -> bool {
        matches!(
            self,
            Self::U64
                | Self::F32
                | Self::Bytes
                | Self::Parameter(_)
                | Self::Future(_)
                | Self::Any
                | Self::Optional(_)
                | Self::Num
                | Self::Func(_)
                | Self::Union(_)
        )
    }

    pub(super) fn numeric(self) -> bool {
        matches!(
            self,
            Self::Int | Self::Narrow(_) | Self::Float | Self::U64 | Self::F32
        )
    }
}

#[derive(Copy, Clone)]
pub(super) struct Binding {
    pub slot: usize,
    pub declaration: usize,
    pub ty: Type,
    pub mutable: bool,
}

#[derive(Default)]
pub(super) struct Scope<'s> {
    frames: Vec<HashMap<&'s str, Binding>>,
    next_slot: usize,
}

impl<'s> Scope<'s> {
    pub fn visible(&self) -> HashMap<&'s str, Binding> {
        self.frames
            .iter()
            .flat_map(|f| f.iter().map(|(&n, &b)| (n, b)))
            .collect()
    }

    pub fn lookup(&self, name: &str) -> Option<Binding> {
        self.frames.iter().rev().find_map(|f| f.get(name)).copied()
    }

    pub fn bind(&mut self, name: Token<'s>, ty: Type, mutable: bool) -> Result<usize, Diagnostic> {
        if self.frames.is_empty() {
            self.enter();
        }
        let frame = self.frames.last_mut().unwrap();
        if frame.contains_key(name.text) {
            return Err(name.coded("KSEM1102", "duplicate binding"));
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        frame.insert(
            name.text,
            Binding {
                slot,
                declaration: name.start,
                ty,
                mutable,
            },
        );
        Ok(slot)
    }

    pub fn reserve(&mut self) -> usize {
        let slot = self.next_slot;
        self.next_slot += 1;
        slot
    }

    pub fn enter(&mut self) {
        self.frames.push(HashMap::new());
    }
    pub fn leave(&mut self) {
        self.frames.pop();
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let word = match *self {
            Self::Narrow(w) => {
                return write!(out, "{}{}", if w.signed { "i" } else { "u" }, w.bits)
            }
            Self::U64 => "u64",
            Self::F32 => "f32",
            Self::Bytes => "bytes",
            Self::Int => "int",
            Self::Float => "float",
            Self::Bool => "bool",
            Self::Text => "str",
            Self::Null => "null",
            Self::Void => "void",
            Self::Any => "any",
            Self::Array => "array",
            Self::Object | Self::Record(_) => "object",
            Self::Class(_) => "class",
            Self::Enum(_) => "enum",
            Self::Char => "char",
            Self::Num => "num",
            Self::Func(_) => "func",
            Self::List(_) => "array",
            Self::Union(_) => "union",
            Self::Parameter(_) => "type parameter",
            Self::Future(_) => "Future",
            Self::Optional(inner) => {
                return write!(
                    out,
                    "{}?",
                    match inner {
                        Scalar::Char => "char",
                        Scalar::Num => "num",
                        Scalar::Int => "int",
                        Scalar::Float => "float",
                        Scalar::Bool => "bool",
                        Scalar::Text => "str",
                        Scalar::Array => "array",
                        Scalar::Object => "object",
                    }
                )
            }
        };
        out.write_str(word)
    }
}
