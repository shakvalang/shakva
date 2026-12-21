use std::fmt::Write;
use unicode_ident::{is_xid_continue, is_xid_start};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub(super) enum Type {
    Unit,
    Int,
    Bool,
    Str,
    Scalar,
    Function(usize),
    Overload(usize),
    Union(usize),
    // Physical layout and visible interface at a specialized direct call.
    View(usize, usize),
    // A closure compiled before its callers knows only the interface and
    // the argument whose extra fields must accompany an inferred return.
    Row(usize, usize),
    Record(usize),
    List(Element),
}

// Stage0 supports a single list layer. Records can in turn contain lists.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub(super) enum Element {
    Int,
    Bool,
    Str,
    Record(usize),
}

impl Element {
    pub(super) fn item(self) -> Type {
        match self {
            Self::Int => Type::Int,
            Self::Str => Type::Str,
            Self::Bool => Type::Bool,
            Self::Record(id) => Type::Record(id),
        }
    }
}

impl Type {
    pub(super) fn c(self) -> String {
        match self {
            Self::Unit | Self::Bool => "int".into(),
            Self::Int => "int64_t".into(),
            Self::Str | Self::Scalar => "shk_str".into(),
            Self::Union(i) => format!("U{i}"),
            Self::Overload(i) => format!("O{i}"),
            Self::Function(i) => format!("F{i}"),
            Self::Record(i) | Self::View(i, _) | Self::Row(i, _) => format!("R{i}"),
            Self::List(_) => "list".into(),
        }
    }
}

#[derive(Clone)]
pub(super) struct Value {
    pub ty: Type,
    pub code: String,
}

pub(super) fn literal(text: &str) -> String {
    // Fixed-width octal escapes preserve UTF-8 bytes and embedded NULs.
    let mut result = String::from("(shk_str){\"");
    for byte in text.bytes() {
        write!(result, "\\{byte:03o}").unwrap();
    }
    write!(result, "\", {}}}", text.len()).unwrap();
    result
}

#[derive(Default)]
pub(super) struct Generator {
    pub source: String,
    pub definitions: String,
    pub functions: String,
    next: usize,
    pub unicode: bool,
}

impl Generator {
    pub fn line(&mut self, statement: impl AsRef<str>) {
        self.source.push_str(statement.as_ref());
        self.source.push('\n');
    }

    // Snapshot even a simple local before later arguments can mutate it.
    pub fn temp(&mut self, ty: Type, expr: impl AsRef<str>) -> Value {
        let code = format!("t{}", self.next);
        self.next += 1;
        self.line(format!("{} {code} = {};", ty.c(), expr.as_ref()));
        Value { ty, code }
    }

    pub fn finish(self) -> String {
        let mut source = String::from(include_str!("runtime.c"));
        if self.unicode {
            // Use the compiler's Unicode versions without a target library dependency.
            ranges(&mut source, "xid_start", is_xid_start);
            ranges(&mut source, "xid_continue", is_xid_continue);
            ranges(&mut source, "white_space", char::is_whitespace);
        }
        source.push_str(&self.definitions);
        source.push_str(&self.functions);
        source.push_str(&self.source);
        source
    }
}

fn ranges(source: &mut String, name: &str, test: fn(char) -> bool) {
    writeln!(
        source,
        "static int {name}(shk_str s) {{ static const int ranges[][2] = {{"
    )
    .unwrap();
    let mut start = None;
    for n in 0..=0x110000 {
        if char::from_u32(n).is_some_and(test) {
            start.get_or_insert(n);
        } else if let Some(lo) = start.take() {
            writeln!(source, "{{{lo},{}}},", n - 1).unwrap();
        }
    }
    source.push_str("}; return contains_scalar(s, ranges, sizeof ranges / sizeof *ranges); }\n");
}
