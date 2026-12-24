mod bodies;
mod functions;
mod joins;
mod tuples;
use super::{
    codegen::{Element, Generator, Type, Value, literal},
    modules::Files,
};
use crate::{
    ci::CompilerInstance,
    diag::Diag,
    source_file::{BytePos, SourceFile, Span, Spanned},
    symbol::{Symbol, SymbolInterner},
    syntax::*,
};
use Type::*;
use bodies::Completion;
use functions::{Exposure, Instance, Key, Lifetime};
use std::collections::{HashMap, HashSet};
use tuples::{Access, Field, Shape, Signature};

type Checked<T> = Result<T, Diag>;

#[derive(Clone)]
struct Binding {
    ty: Type,
    code: String,
    declaration: Span,
    access: Access,
    borrowed: bool,
    public_variable: bool,
}

#[derive(Clone, Default)]
struct Scope<'a> {
    id: usize,
    vars: HashMap<Symbol, Binding>,
    functions: Vec<&'a crate::syntax::Function>,
    aliases: HashMap<Symbol, &'a TypeName>,
    resolved: HashMap<Symbol, Type>,
    pending: HashMap<Symbol, Span>,
}

struct Exit<'a> {
    module: Option<(&'a ShakvaFile, usize)>,
    hint: Option<Type>,
    returns: Vec<(usize, Value)>,
    slot: usize,
}

struct Analyzer<'a> {
    syms: &'a SymbolInterner,
    files: &'a Files,
    scopes: Vec<Scope<'a>>,
    shapes: Vec<Shape>,
    signatures: Vec<Signature>,
    instances: HashMap<Key, Instance>,
    imports: HashMap<usize, Type>,
    resolving: Vec<(usize, Symbol, usize)>,
    next_id: usize,
    loop_depth: usize,
    value_depth: usize,
    exit: Option<Exit<'a>>,
    overloads: Vec<Vec<Type>>,
    unions: Vec<Vec<Type>>,
    reserved: Vec<String>,
    out: Generator,
}

pub(crate) fn compile_package(
    ci: &CompilerInstance,
    files: &[std::sync::Arc<SourceFile>],
) -> Option<String> {
    let result = Files::load(ci, files).and_then(|files| {
        let mut a = Analyzer {
            syms: &ci.syms,
            files: &files,
            scopes: vec![],
            shapes: vec![],
            signatures: vec![],
            instances: HashMap::new(),
            imports: HashMap::new(),
            resolving: vec![],
            next_id: 0,
            loop_depth: 0,
            value_depth: 0,
            exit: None,
            overloads: vec![],
            unions: vec![],
            reserved: vec![],
            out: Generator::default(),
        };
        // Dependencies precede importers. Each generated initializer is
        // reusable, while its locals and effects belong to a single call.
        for (i, file) in files.modules.iter().enumerate() {
            let v = a.module(file)?;
            let body = std::mem::take(&mut a.out.source);
            a.out
                .definitions
                .push_str(&format!("static {} import{i}(void);\n", v.ty.c()));
            a.out.functions.push_str(&format!(
                "static {} import{i}(void) {{\n{body}return {};\n}}\n",
                v.ty.c(),
                v.code
            ));
            a.imports.insert(i, v.ty);
        }
        a.out.line("int main(void) {");
        for root in &files.roots {
            a.module(root)?;
        }
        a.out.line("return 0;\n}");
        Ok(a.out.finish())
    });
    result.map_err(|error| ci.dctx.accumulate(error)).ok()
}

impl<'a> Analyzer<'a> {
    fn fresh(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    fn push(&mut self) {
        let id = self.fresh();
        self.scopes.push(Scope {
            id,
            ..Scope::default()
        })
    }
    fn scope(&mut self) -> &mut Scope<'a> {
        self.scopes.last_mut().expect("a lexical scope is active")
    }
    fn lookup(&self, name: Symbol) -> Option<&Binding> {
        self.scopes.iter().rev().find_map(|s| s.vars.get(&name))
    }

    fn check_name(&self, name: Symbol, span: Span) -> Checked<()> {
        let text = self.syms.spelling(name);
        if matches!(
            text.as_str(),
            "print" | "println" | "eprint" | "eprintln" | "readStdin" | "exit"
        ) {
            return Err(Diag::error(
                span,
                format!("cannot shadow `std.core.{text}`"),
            ));
        }
        Ok(())
    }

    fn declare(&mut self, name: Symbol, span: Span, ty: Type, code: String) -> Checked<()> {
        self.check_name(name, span)?;

        if self
            .lookup(name)
            .is_some_and(|b| matches!(b.access, Access::Constant(_)))
        {
            return Err(Diag::error(span, "cannot bind a visible constant"));
        }
        self.scope().pending.remove(&name);
        let scope = self.scopes.last_mut().expect("bindings belong to a scope");
        if let Some(previous) = scope.vars.get(&name) {
            return Err(Diag::error(span, "duplicate binding in this scope")
                .label(previous.declaration, "first declared here"));
        }
        scope.vars.insert(
            name,
            Binding {
                ty,
                code,
                declaration: span,
                access: Access::Variable,
                borrowed: false,
                public_variable: false,
            },
        );
        Ok(())
    }

    fn place_name(&self, name: Symbol, span: Span) -> Checked<Binding> {
        let Some(b) = self.lookup(name) else {
            if self.named(name).is_some() {
                return Err(Diag::error(span, "cannot modify a named function"));
            }
            return Err(Diag::error(
                span,
                format!("unknown name `{}`", self.syms.spelling(name)),
            ));
        };
        Ok(b.clone())
    }

    fn place(&self, expr: &'a Expr) -> Checked<Binding> {
        match &expr.kind {
            ExprKind::Ref(name) => {
                let b = self.place_name(*name, expr.span)?;
                if b.access != Access::Variable {
                    return Err(Diag::error(expr.span, "cannot modify a constant"));
                }
                Ok(b)
            }
            ExprKind::Field(base, name) => {
                let b = self.place(base)?;
                let (i, f) = self.field(b.ty, *name)?;
                if f.access != Access::Variable {
                    return Err(Diag::error(name.span, "cannot modify a read-only member"));
                }
                Ok(Binding {
                    ty: f.ty,
                    code: format!("{}.f{i}", b.code),
                    ..b
                })
            }
            _ => Err(Diag::error(expr.span, "expected a variable or field")),
        }
    }

    fn expect(&mut self, e: &'a Expr, ty: Type) -> Checked<String> {
        let v = self.value(e, Some(ty))?;
        Ok(self.coerce(v, ty, e.span)?.code)
    }
    fn check_type(actual: Type, span: Span, expected: Type) -> Checked<()> {
        if actual == expected {
            return Ok(());
        }
        Err(Diag::error(
            span,
            match (expected, actual) {
                (Int, Str) => "expected an integer, found a string",
                (Int, Bool) => "expected an integer, found a boolean",
                (Int, Scalar) => "expected an integer, found `str | unit`",
                (Bool, _) => "expected a boolean condition",
                _ => "value has an incompatible type",
            },
        ))
    }

    fn value(&mut self, mut e: &'a Expr, hint: Option<Type>) -> Checked<Value> {
        while let ExprKind::Paren { inner } = &e.kind {
            e = inner;
        }
        // Suffixes at different parenthesis levels can combine into a much
        // deeper tree than the parser's recursive descent.
        if self.value_depth >= MAX_DEPTH {
            return Err(Diag::error(e.span, "stage0 nesting limit exceeded"));
        }
        self.value_depth += 1;
        let value = self.lower_value(e, hint);
        self.value_depth -= 1;
        value
    }

    fn lower_value(&mut self, e: &'a Expr, hint: Option<Type>) -> Checked<Value> {
        use ExprKind as E;
        let (ty, code) = match &e.kind {
            E::LitConst(d) => {
                let text = self.syms.spelling(d.sym);
                if matches!(d.kind, LitConstKind::Str { .. }) {
                    (Str, literal(&text))
                } else {
                    let n = text.parse::<i64>().map_err(|_| {
                        Diag::error(
                            e.span,
                            "integer literal exceeds the stage0 signed 64-bit limit",
                        )
                    })?;
                    (Int, format!("INT64_C({n})"))
                }
            }
            E::Bool(b) => (Bool, i32::from(*b).to_string()),

            E::Ref(name) => {
                if let Some((level, _)) = self.named(*name) {
                    return self.function_value(level, *name, e.span, hint, Exposure::Local);
                }
                let b = self.place_name(*name, e.span)?;
                if matches!(b.access, Access::Constant(_))
                    && self.exit.as_ref().is_some_and(|x| x.module.is_some())
                    && b.declaration.lo() > e.span.lo()
                {
                    return Err(Diag::error(
                        e.span,
                        "constant is not visible before its initializer",
                    )
                    .label(b.declaration, "declared here"));
                }
                if b.access == Access::LocalClosure {
                    return Err(Diag::error(e.span, "mutable capture may escape")
                        .label(b.declaration, "closure created here"));
                }
                (b.ty, b.code)
            }
            E::Field(base, name) => {
                let v = self.value(base, None)?;
                if let Union(id) = v.ty {
                    return self.shared_field(id, &v.code, *name);
                }
                let (i, f) = self.field(v.ty, *name)?;
                if f.access == Access::Alias {
                    return Err(Diag::error(name.span, "a type is not a value"));
                }
                (f.ty, format!("{}.f{i}", v.code))
            }
            E::Tuple(fields) => return self.literal_tuple(fields, hint),
            E::Module(file) => return self.module(file),
            E::Import => {
                let i = self.files.edges[&e.span.lo()];
                (self.imports[&i], format!("import{i}()"))
            }
            E::If { .. } => return self.if_value(e, hint),
            E::Lambda(f) => return self.closure(self.scopes.len() - 1, f, e.span, hint),
            E::List(items) => {
                let mut values = vec![];
                let mut element = if let Some(List(el)) = hint {
                    Some(el)
                } else {
                    None
                };
                for item in items {
                    let v = self.value(item, element.map(Element::item))?;
                    let el = match v.ty {
                        Int => Element::Int,
                        Bool => Element::Bool,
                        Str => Element::Str,
                        Record(i) => Element::Record(i),
                        _ => return Err(Diag::error(item.span, "unsupported list element")),
                    };
                    Self::check_type(v.ty, item.span, element.get_or_insert(el).item())?;
                    values.push(v.code)
                }
                let Some(element) = element else {
                    return Err(Diag::error(e.span, "stage0 needs an expected list type"));
                };
                let result = self.out.temp(List(element), "{0}");
                for code in values {
                    self.out
                        .line(format!("push(&{}, &{code}, sizeof {code});", result.code))
                }
                return Ok(result);
            }
            E::Index(base, index) => {
                let v = self.value(base, None)?;
                let List(element) = v.ty else {
                    return Err(Diag::error(base.span, "expected a list"));
                };
                let index = self.expect(index, Int)?;
                let ty = element.item();
                (
                    ty,
                    format!("*({0} *)element({1}, {index}, sizeof({0}))", ty.c(), v.code),
                )
            }
            E::Prefix { op, rhs } if matches!(op.value, PrefixOp::Not) => {
                (Bool, format!("!{}", self.expect(rhs, Bool)?))
            }
            E::Infix { .. } => return self.infix(e),
            E::Compare { first, rest } => return self.compare(first, rest),

            E::Call { callee, args } => {
                if let E::Ref(name) = callee.kind {
                    return self.call(name, callee.span, e.span, None, args);
                }
                let fun = self.value(callee, None)?;
                return self.invoke(vec![], Some(fun), None, args, e.span);
            }
            E::MethodCall {
                receiver,
                name,
                args,
            } => return self.call(name.value, name.span, e.span, Some(receiver), args),
            _ => return Err(Diag::error(e.span, "expected a value")),
        };
        Ok(self.out.temp(ty, code))
    }

    fn infix(&mut self, mut e: &'a Expr) -> Checked<Value> {
        use InfixOp::*;
        // Walk the left spine iteratively so long sums do not consume one
        // stack frame per operator. Right operands still run in source order.
        let mut pending = Vec::new();
        while let ExprKind::Infix { lhs, op, rhs } = &e.kind {
            pending.push((lhs.span, op, rhs));
            e = lhs;
        }
        let mut value = self.value(e, None)?;
        for (span, op, rhs) in pending.into_iter().rev() {
            let a = &value.code;
            match op.value {
                And | Or => {
                    Self::check_type(value.ty, span, Bool)?;
                    let invert = if matches!(op.value, Or) { "!" } else { "" };
                    self.out.line(format!("if ({invert}{a}) {{"));
                    let b = self.expect(rhs, Bool)?;
                    self.out.line(format!("{a} = {b}; }}"));
                }
                Add | Sub | Mul => {
                    Self::check_type(value.ty, span, Int)?;
                    let b = self.expect(rhs, Int)?;
                    let function = if matches!(op.value, Mul) {
                        "checked_mul"
                    } else if matches!(op.value, Add) {
                        "checked_add"
                    } else {
                        "checked_sub"
                    };
                    value = self.out.temp(Int, format!("{function}({a}, {b})"));
                }
                _ => return Err(Diag::error(op.span, "unsupported operator")),
            }
        }
        Ok(value)
    }

    fn compare(
        &mut self,
        first: &'a Expr,
        rest: &'a [(Spanned<CompareOp>, Expr)],
    ) -> Checked<Value> {
        use CompareOp::*;
        let mut left = self.value(first, None)?;
        let mut left_span = first.span;
        let result = self.out.temp(Bool, "1");
        for (i, (op, rhs)) in rest.iter().enumerate() {
            // Keep each middle operand in scope for the next comparison.
            if i != 0 {
                self.out.line(format!("if ({}) {{", result.code));
            }
            if matches!(op.value, Lt) {
                Self::check_type(left.ty, left_span, Int)?;
            }
            let a = &left.code;
            let b = self.expect(rhs, left.ty)?;
            let test = match (&op.value, left.ty) {
                (Eq, Str) => format!("equal({a}, {b})"),
                (Ne, Str) => format!("!equal({a}, {b})"),
                (Eq, Bool | Int) => format!("{a} == {b}"),
                (Ne, Bool | Int) => format!("{a} != {b}"),
                (Lt, Int) => format!("{a} < {b}"),
                _ => return Err(Diag::error(op.span, "unsupported comparison operands")),
            };
            self.out.line(format!("{} = {test};", result.code));
            left.code = b;
            left_span = rhs.span;
        }
        for _ in 1..rest.len() {
            self.out.line("}");
        }
        Ok(result)
    }

    fn reserve(&mut self, arg: &'a Expr) -> Checked<Binding> {
        let ExprKind::InOut(path) = &arg.kind else {
            return Err(Diag::error(arg.span, "expected an inout argument"));
        };
        let b = self.place(path)?;
        // Compare whole generated path components (v1 and v10 are disjoint).
        let contains = |a: &str, b: &str| {
            b.strip_prefix(a)
                .is_some_and(|s| s.is_empty() || s.starts_with('.'))
        };
        if self
            .reserved
            .iter()
            .any(|p| contains(p, &b.code) || contains(&b.code, p))
        {
            return Err(Diag::error(arg.span, "overlapping inout arguments"));
        }
        self.reserved.push(b.code.clone());
        Ok(b)
    }

    fn call(
        &mut self,
        name: Symbol,
        site: Span,
        span: Span,
        receiver: Option<&'a Expr>,
        args: &'a [Expr],
    ) -> Checked<Value> {
        let text = self.syms.spelling(name);

        let saved = self.reserved.len();
        let named = self.named(name);
        let mut member = None;
        let mut base_value = None;
        let mut base_borrowed = false;
        if let Some(base) = receiver {
            if matches!(base.kind, ExprKind::InOut(_)) {
                if named.is_some() || self.lookup(name).is_some() {
                    let b = self.reserve(base)?;
                    base_borrowed = true;
                    base_value = Some(Value {
                        ty: b.ty,
                        code: b.code,
                    })
                }
            } else {
                let base = self.value(base, None)?;
                let token = Token {
                    sym: name,
                    span: site,
                    kind: TokenKind::Ident,
                    line_break_before: false,
                };
                if let Union(id) = base.ty {
                    if self.unions[id]
                        .iter()
                        .all(|&t| self.field(t, token).is_ok())
                    {
                        member = Some(self.shared_field(id, &base.code, token)?);
                    }
                } else if let Ok((i, field)) = self.field(base.ty, token)
                    && matches!(field.ty, Function(_) | Overload(_))
                    && field.access != Access::Alias
                {
                    member = Some(Value {
                        ty: field.ty,
                        code: format!("{}.f{i}", base.code),
                    });
                }
                base_value = Some(base);
            }
        }
        if named.is_some() || member.is_some() || self.lookup(name).is_some() {
            let callee = if named.is_none() {
                self.lookup(name)
                    .cloned()
                    .map(|b| self.out.temp(b.ty, b.code))
            } else {
                None
            };
            let mut free = vec![];
            if let Some((index, _)) = named {
                for f in self.overloads(index, name) {
                    free.push(Target::Named(index, f, self.params(index, f)?));
                }
            } else if let Some(v) = callee {
                free.push(Target::Value(v))
            }

            let base = base_value.map(|v| (v, base_borrowed));
            let result = self.invoke(free, member, base, args, span)?;
            self.reserved.truncate(saved);
            return Ok(result);
        }
        let Some(base) = receiver else {
            if text == "readStdin" && args.is_empty() {
                return Ok(self.out.temp(Str, "read_stdin()"));
            }
            if let ("exit", [status]) = (text.as_str(), args) {
                let code = self.expect(status, Int)?;
                self.out
                    .line(format!("exit({code} == 0 ? EXIT_SUCCESS : EXIT_FAILURE);"));
                return Ok(self.out.temp(Unit, "0"));
            }
            if !matches!(text.as_str(), "print" | "println" | "eprint" | "eprintln") {
                return Err(Diag::error(site, format!("unknown function `{text}`")));
            }
            let [arg] = args else {
                return Err(Diag::error(span, "expected one argument"));
            };
            let stream = if text.starts_with('e') {
                "stderr"
            } else {
                "stdout"
            };
            let v = self.value(arg, None)?;
            let s = v.code;
            match v.ty {
                Int => self
                    .out
                    .line(format!("fprintf({stream}, \"%\" PRId64, {s});")),
                Str => self
                    .out
                    .line(format!("fwrite({s}.data, 1, {s}.len, {stream});")),
                _ => return Err(Diag::error(arg.span, "expected an integer or string")),
            }
            if text.ends_with("ln") {
                self.out.line(format!("fputc('\\n', {stream});"));
            }
            return Ok(self.out.temp(Unit, "0"));
        };
        if let ("push", [item]) = (text.as_str(), args) {
            let b = self.reserve(base)?;
            let List(element) = b.ty else {
                return Err(Diag::error(base.span, "expected a list"));
            };
            let item = self.expect(item, element.item())?;
            self.out
                .line(format!("push(&{}, &{item}, sizeof {item});", b.code));
            self.reserved.truncate(saved);
            return Ok(self.out.temp(Unit, "0"));
        }
        let v = base_value.ok_or_else(|| Diag::error(site, "unknown inout method"))?;
        let s = v.code;
        if text == "len" && args.is_empty() && matches!(v.ty, List(_)) {
            return Ok(self.out.temp(Int, format!("{s}.len")));
        }
        if matches!(v.ty.visible(), Record(_)) {
            return Err(Diag::error(
                site,
                format!("no callable member or free function `{text}`"),
            ));
        }
        if v.ty != Str {
            return Err(Diag::error(
                base.span,
                format!("`{text}` requires a string"),
            ));
        }
        let (ty, expr) = match (text.as_str(), args) {
            ("byteLen", []) => (Int, format!("{s}.len")),
            ("isAsciiDigit", []) => (Bool, format!("is_ascii_digit({s})")),
            ("isXidStart" | "isXidContinue" | "isWhiteSpace", []) => {
                self.out.unicode = true;
                let func = match text.as_str() {
                    "isXidStart" => "xid_start",
                    "isXidContinue" => "xid_continue",
                    _ => "white_space",
                };
                (Bool, format!("{func}({s})"))
            }
            ("scalarAt", [pos]) => (
                Scalar,
                format!("scalar_at({s}, {})", self.expect(pos, Int)?),
            ),
            ("sliceBytes", [lo, hi]) => (
                Str,
                format!(
                    "slice({s}, {}, {})",
                    self.expect(lo, Int)?,
                    self.expect(hi, Int)?
                ),
            ),
            ("startsWithAt", [prefix, pos]) => (
                Bool,
                format!(
                    "starts_with({s}, {}, {})",
                    self.expect(prefix, Str)?,
                    self.expect(pos, Int)?
                ),
            ),
            ("byteLen" | "isAsciiDigit", [arg, ..]) => {
                return Err(Diag::error(
                    arg.span,
                    "expected a method call with no arguments",
                ));
            }
            ("scalarAt", _) => return Err(Diag::error(span, "`scalarAt` expects one byte offset")),
            _ => return Err(Diag::error(site, format!("unknown method `{text}`"))),
        };
        Ok(self.out.temp(ty, expr))
    }

    fn invoke(
        &mut self,
        free: Vec<Target<'a>>,
        member: Option<Value>,
        base: Option<(Value, bool)>,
        args: &'a [Expr],
        span: Span,
    ) -> Checked<Value> {
        let saved = self.reserved.len();
        let offset = usize::from(base.is_some());
        // Select on types and arity before checking any passing modes.
        let mut candidates = vec![];
        for (target, skip) in free
            .into_iter()
            .map(|t| (t, 0))
            .chain(member.map(|m| (Target::Value(m), offset)))
        {
            match target {
                Target::Named(index, f, p) => {
                    candidates.push((Target::Named(index, f, p.clone()), p, skip))
                }
                Target::Value(v) => {
                    if let Function(i) = v.ty {
                        candidates.push((
                            Target::Value(v),
                            self.signatures[i].params.clone(),
                            skip,
                        ));
                    } else if let Overload(id) = v.ty {
                        for (n, &ty) in self.overloads[id].iter().enumerate() {
                            let Function(i) = ty else { unreachable!() };
                            candidates.push((
                                Target::Value(Value {
                                    ty,
                                    code: format!("{}.f{n}", v.code),
                                }),
                                self.signatures[i].params.clone(),
                                skip,
                            ));
                        }
                    }
                }
            }
        }
        if candidates.is_empty() {
            return Err(Diag::error(span, "expected a function"));
        }
        let mut actual = vec![];
        if let Some(v) = base {
            actual.push((v.0, v.1, span))
        }
        for (i, arg) in args.iter().enumerate() {
            let hint = candidates
                .iter()
                .filter(|(_, params, skip)| params.len() + skip == args.len() + offset)
                .find_map(|(_, p, skip)| p.get(i + offset - skip).map(|p| p.1));
            if let ExprKind::Spread(inner) = &arg.kind {
                let tuple = self.value(inner, None)?;
                if tuple.ty == Unit {
                    continue;
                }
                let Record(id) = tuple.ty else {
                    return Err(Diag::error(arg.span, "expected a positional tuple"));
                };
                if self.shapes[id].open {
                    return Err(Diag::error(arg.span, "cannot spread an open tuple"));
                }
                for n in 0..self.shapes[id].fields.len() {
                    let key = Token {
                        sym: self.syms.intern(&n.to_string()),
                        span: arg.span,
                        kind: TokenKind::Ident,
                        line_break_before: false,
                    };
                    let (pos, f) = self
                        .field(tuple.ty, key)
                        .map_err(|_| Diag::error(arg.span, "expected a positional tuple"))?;
                    actual.push((
                        Value {
                            ty: f.ty,
                            code: format!("{}.f{pos}", tuple.code),
                        },
                        false,
                        arg.span,
                    ))
                }
            } else if matches!(arg.kind, ExprKind::InOut(_)) {
                let b = self.reserve(arg)?;
                actual.push((
                    Value {
                        ty: b.ty,
                        code: b.code,
                    },
                    true,
                    arg.span,
                ))
            } else {
                actual.push((self.value(arg, hint)?, false, arg.span))
            }
        }
        for (target, params, skip) in &mut candidates {
            if let Target::Named(_, f, _) = target {
                for ((p, decl), v) in params.iter_mut().zip(&f.params).zip(&actual[*skip..]) {
                    if decl.ty.is_none() {
                        p.1 = v.0.ty
                    }
                }
            }
        }
        let fits = |params: &[(bool, Type)], skip: usize| {
            params.len() + skip == actual.len()
                && params
                    .iter()
                    .zip(&actual[skip..])
                    .all(|(p, a)| self.accepts(p.1, a.0.ty))
        };
        if candidates.len() > 1 {
            candidates.retain(|(_, p, skip)| fits(p, *skip));
            if candidates.is_empty() {
                return Err(Diag::error(span, "no applicable function"));
            }
            if candidates.len() > 1 {
                let both =
                    candidates.iter().any(|c| c.2 == 1) && candidates.iter().any(|c| c.2 == 0);
                return Err(Diag::error(
                    span,
                    if both {
                        "ambiguous call: use `(x.f)(...)` or `f(x, ...)`"
                    } else {
                        "ambiguous overload"
                    },
                ));
            }
        }
        let (target, mut params, skip) = candidates.pop().expect("one applicable call");
        if params.len() + skip != actual.len() {
            return Err(Diag::error(span, "wrong number of arguments"));
        }
        let mut values = vec![];
        let mut rows = vec![];
        for ((mode, ty), (v, borrow, site)) in params.iter_mut().zip(actual.into_iter().skip(skip))
        {
            rows.push(v.clone());
            if *mode != borrow {
                return Err(Diag::error(
                    site,
                    if *mode {
                        "expected an inout argument"
                    } else {
                        "unexpected inout argument"
                    },
                ));
            }
            if let Target::Named(..) = target
                && let Record(want) = *ty
                && let Record(have) = v.ty.storage()
                && self.accepts(*ty, v.ty)
                && *ty != v.ty
            {
                *ty = View(have, want);
                values.push(if borrow {
                    format!("&{}", v.code)
                } else {
                    v.code
                });
            } else if borrow {
                if *ty != v.ty {
                    return Err(Diag::error(site, "incompatible inout type"));
                }
                values.push(format!("&{}", v.code));
            } else {
                values.push(self.coerce(v, *ty, site)?.code)
            }
        }
        let (ty, code, env) = match target {
            Target::Named(index, f, _) => {
                let instance = self.build(index, f, &params, span)?;
                let env = self.environment(&instance, Lifetime::Call, span)?;
                (
                    instance.result.expect("a compiled function has a result"),
                    format!("fn{}", instance.id),
                    env,
                )
            }
            Target::Value(v) => {
                let Function(i) = v.ty else { unreachable!() };
                (
                    self.signatures[i].result,
                    format!("{}.call", v.code),
                    format!("{}.env", v.code),
                )
            }
        };
        values.insert(0, env);
        self.reserved.truncate(saved);
        let result = self.out.temp(ty, format!("{code}({})", values.join(", ")));
        if let Row(interface, param) = ty {
            let Some(original) = rows.get(param) else {
                return Err(Diag::error(span, "cannot infer the returned open tuple"));
            };
            let Record(layout) = original.ty.storage() else {
                return Err(Diag::error(span, "expected an open tuple argument"));
            };
            let restored = self.out.temp(original.ty, &original.code);
            for (i, f) in self.shapes[interface].fields.iter().enumerate() {
                if f.access != Access::Variable {
                    continue;
                }
                let Some(pos) = self.shapes[layout]
                    .fields
                    .iter()
                    .position(|v| v.name == f.name)
                else {
                    return Err(Diag::error(span, "cannot recover the returned open tuple"));
                };
                self.out
                    .line(format!("{}.f{pos} = {}.f{i};", restored.code, result.code))
            }
            return Ok(restored);
        }
        Ok(result)
    }
    fn block(&mut self, exprs: &'a [Expr]) -> Checked<()> {
        self.push();
        for expr in exprs {
            self.statement(expr)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn statement(&mut self, e: &'a Expr) -> Checked<()> {
        use ExprKind as E;
        match &e.kind {
            E::Bind { pat, init } => {
                if let Pattern::Ident(name) = pat.value
                    && let E::Lambda(f) = &init.kind
                {
                    let (v, borrowed) = self.local_closure(f, init.span)?;
                    self.destructure(pat, v)?;
                    if borrowed {
                        let b = self
                            .scope()
                            .vars
                            .get_mut(&name)
                            .expect("a lambda was just bound");
                        b.access = Access::LocalClosure;
                        b.borrowed = true;
                    }
                } else {
                    let v = self.value(init, None)?;
                    self.destructure(pat, v)?;
                }
                if let Some((file, index)) = self.exit.as_ref().and_then(|e| e.module)
                    && index + 1 == self.scopes.len()
                {
                    let mut names = vec![];
                    pat.value.names(pat.span, &mut names);
                    for name in names {
                        if file.public.contains(&name)
                            && let Some(b) = self.scope().vars.get_mut(&name.sym)
                        {
                            b.public_variable = true
                        }
                    }
                }
            }
            E::Assign { place, op, rhs } => {
                let b = self.place(place)?;
                let code = match op {
                    AssignOp::Set => {
                        let v = self.value(rhs, Some(b.ty))?;
                        if let Union(i) = b.ty
                            && self.unions[i].contains(&v.ty)
                        {
                            self.wrap(b.ty, &v)
                        } else if v.ty != b.ty {
                            return Err(Diag::error(
                                rhs.span,
                                "assignment changes the type of the binding",
                            )
                            .label(b.declaration, "declared here"));
                        } else {
                            v.code
                        }
                    }
                    AssignOp::Add => {
                        if b.ty != Int {
                            return Err(Diag::error(
                                place.span,
                                "`+=` requires an integer binding",
                            ));
                        }
                        let left = self.out.temp(Int, &b.code);
                        let right = self.expect(rhs, Int)?;
                        format!("checked_add({}, {right})", left.code)
                    }
                };
                self.out.line(format!("{} = {code};", b.code));
            }

            E::Return { expr } => {
                let hint = self.exit.as_ref().and_then(|e| e.hint);
                let value = if let Some(expr) = expr {
                    self.value(expr, hint)?
                } else {
                    Value {
                        ty: Unit,
                        code: "0".into(),
                    }
                };
                self.complete(value, e.span, Completion::Explicit)?;
            }
            E::Break { .. } | E::Continue => {
                let keyword = if matches!(e.kind, E::Continue) {
                    "continue"
                } else {
                    "break"
                };
                if self.loop_depth == 0 {
                    return Err(Diag::error(e.span, format!("`{keyword}` outside a loop")));
                }
                self.out.line(format!("{keyword};"));
            }
            E::While { body, .. } | E::Loop { body } => {
                self.out.line("for (;;) {");
                if let E::While { cond, .. } = &e.kind {
                    let test = self.expect(cond, Bool)?;
                    self.out.line(format!("if (!{test}) break;"));
                }
                self.loop_depth += 1;
                self.block(&body.value.exprs)?;
                self.loop_depth -= 1;
                self.out.line("}");
            }
            E::If {
                if_branch,
                elif_branches,
                else_branch,
            } => {
                let test = self.expect(&if_branch.value.cond, Bool)?;
                self.out.line(format!("if ({test}) {{"));
                self.block(&if_branch.value.body.value.exprs)?;
                for branch in elif_branches {
                    self.out.line("} else {");
                    let test = self.expect(&branch.value.cond, Bool)?;
                    self.out.line(format!("if ({test}) {{"));
                    self.block(&branch.value.body.value.exprs)?;
                }
                if let Some(branch) = else_branch {
                    self.out.line("} else {");
                    self.block(&branch.value.body.value.exprs)?;
                }
                for _ in 0..=elif_branches.len() {
                    self.out.line("}");
                }
            }
            E::Match { scrutinee, arms } => {
                let value = self.value(scrutinee, None)?;
                if matches!(value.ty, Union(_) | Record(_) | View(..)) {
                    return self.structural_match(value, arms, e.span);
                }
                if value.ty != Scalar {
                    return Err(Diag::error(
                        scrutinee.span,
                        "stage0 expects `str | unit` in a match",
                    ));
                }
                let [unit, rest @ ..] = arms.as_slice() else {
                    return Err(Diag::error(e.span, "missing match arms"));
                };
                if rest.is_empty() {
                    return Err(Diag::error(
                        e.span,
                        "stage0 requires a unit arm and a scalar fallback",
                    ));
                }
                if !matches!(unit.value.pat.value, Pattern::Unit) || unit.value.guard.is_some() {
                    return Err(Diag::error(
                        unit.value.pat.span,
                        "stage0 expects an unguarded `()` in the first arm",
                    ));
                }
                self.out
                    .line(format!("if ({}.data == NULL) {{", value.code));
                self.block(&unit.value.body.value.exprs)?;
                self.out.line("} else {");
                for (i, arm) in rest.iter().enumerate() {
                    self.push();
                    let pat = &arm.value.pat;
                    match pat.value {
                        Pattern::Ident(name) => {
                            let v = self.out.temp(Str, &value.code);
                            self.declare(name, pat.span, Str, v.code)?;
                        }
                        Pattern::Wildcard => {}
                        _ => {
                            return Err(Diag::error(
                                pat.span,
                                "expected a name or `_` after the unit arm",
                            ));
                        }
                    }
                    if let Some(guard) = &arm.value.guard {
                        if i + 1 == rest.len() {
                            return Err(Diag::error(
                                guard.span,
                                "the final scalar arm must be unguarded",
                            ));
                        }
                        let test = self.expect(guard, Bool)?;
                        self.out.line(format!("if ({test}) {{"));
                    } else if i + 1 != rest.len() {
                        return Err(Diag::error(
                            arm.span,
                            "only the final scalar arm may omit its guard",
                        ));
                    }
                    self.block(&arm.value.body.value.exprs)?;
                    if arm.value.guard.is_some() {
                        self.out.line("} else {");
                    }
                    self.scopes.pop();
                }
                for _ in rest {
                    self.out.line("}");
                }
            }
            _ => {
                self.value(e, None)?;
            }
        }
        Ok(())
    }
}

enum Target<'a> {
    Named(usize, &'a crate::syntax::Function, Vec<(bool, Type)>),
    Value(Value),
}
