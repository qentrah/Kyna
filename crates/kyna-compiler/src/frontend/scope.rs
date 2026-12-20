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
    pub(super) fn ty(self) -> Type {
        match self {
            Self::Int => Type::Int,
            Self::Float => Type::Float,
            Self::Bool => Type::Bool,
            Self::Text => Type::Text,
            Self::Char => Type::Char,
            Self::Num => Type::Num,
            Self::Array => Type::Array,
            Self::Object => Type::Object,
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
    pub declaration: usize,
    pub slot: usize,
    pub ty: Type,
    pub mutable: bool,
    pub origin: Option<usize>,
}

impl Binding {
    pub fn new(ty: Type, mutable: bool, origin: Option<usize>) -> Self {
        Self {
            declaration: usize::MAX,
            slot: 0,
            ty,
            mutable,
            origin,
        }
    }
}

#[derive(Default)]
pub(super) struct Scope<'s> {
    frames: Vec<HashMap<&'s str, Binding>>,
    next_slot: usize,
    non_null: Vec<(usize, usize)>,
    assigned: std::collections::HashSet<usize>,
    closure_writes: std::collections::HashSet<usize>,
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
        self.insert(name, Binding::new(ty, mutable, None))
    }

    pub fn insert(&mut self, name: Token<'s>, mut binding: Binding) -> Result<usize, Diagnostic> {
        if self.frames.is_empty() {
            self.enter();
        }
        let frame = self.frames.last_mut().unwrap();
        if frame.contains_key(name.text) {
            return Err(name.coded("KSEM1102", "duplicate binding"));
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        if binding.declaration == usize::MAX {
            binding.declaration = name.offset;
        }
        binding.slot = slot;
        frame.insert(name.text, binding);
        Ok(slot)
    }

    pub fn reserve(&mut self) -> usize {
        let slot = self.next_slot;
        self.next_slot += 1;
        slot
    }

    // Facts apply only to local slots. Never change the binding's write type.
    pub fn mark_present(&mut self, slot: usize) {
        self.non_null.push((slot, self.frames.len()));
    }

    pub fn present(&self, slot: usize) -> bool {
        self.non_null.iter().any(|&(s, _)| s == slot)
    }

    pub fn capture_writes(&mut self, inner: &Self, captures: &[(usize, usize)]) {
        for &(outer, local) in captures {
            if inner.assigned.contains(&local) || inner.closure_writes.contains(&local) {
                self.closure_writes.insert(outer);
            }
        }
    }

    // A callback may escape or be invoked through an alias. Only discard
    // guards for slots that a nested function can actually write.
    pub fn after_call(&mut self) {
        self.non_null
            .retain(|(slot, _)| !self.closure_writes.contains(slot));
    }

    pub fn assigned(&mut self, slot: usize) {
        self.assigned.insert(slot);
        self.non_null.retain(|&(s, _)| s != slot);
    }

    pub fn forget_guards(&mut self) {
        self.non_null.clear();
    }

    pub fn enter(&mut self) {
        self.frames.push(HashMap::new());
    }
    pub fn leave(&mut self) {
        self.frames.pop();
        self.non_null
            .retain(|&(_, depth)| depth <= self.frames.len());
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
            Self::Optional(inner) => return write!(out, "{}?", inner.ty()),
        };
        out.write_str(word)
    }
}
