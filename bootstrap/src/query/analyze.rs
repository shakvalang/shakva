use super::codegen::{Element, Generator, Type, Value, literal};
use crate::{
    ci::CompilerInstance,
    diag::Diag,
    source_file::{SourceFile, Span, Spanned},
    symbol::{Symbol, SymbolInterner},
    syntax::*,
};
use Type::*;
use std::collections::HashMap;

type Checked<T> = Result<T, Diag>;

struct Binding {
    ty: Type,
    code: String,
    declaration: Span,
}

struct Analyzer<'a> {
    syms: &'a SymbolInterner,
    file: &'a ShakvaFile,
    record_ids: HashMap<Symbol, usize>,
    scopes: Vec<HashMap<Symbol, Binding>>,
    next_id: usize,
    loop_depth: usize,
    value_depth: usize,
    result: Option<Type>,
    reserved: Vec<String>,
    out: Generator,
}

pub(crate) fn compile_package(
    ci: &CompilerInstance,
    files: &[std::sync::Arc<SourceFile>],
) -> Option<String> {
    let result = files
        .iter()
        .try_fold(ShakvaFile::default(), |mut package, source| {
            let file = parse_file(source, &ci.syms)?;
            package.records.extend(file.records);
            package.functions.extend(file.functions);
            package.constants.extend(file.constants);
            package.exprs.extend(file.exprs);
            Ok(package)
        })
        .and_then(|file| {
            Analyzer {
                syms: &ci.syms,
                file: &file,
                record_ids: file
                    .records
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (r.name.sym, i))
                    .collect(),
                scopes: vec![],
                next_id: 0,
                loop_depth: 0,
                value_depth: 0,
                result: None,
                reserved: vec![],
                out: Generator::default(),
            }
            .compile()
        });
    result.map_err(|error| ci.dctx.accumulate(error)).ok()
}

impl Analyzer<'_> {
    fn resolve(&self, name: &TypeName) -> Checked<Type> {
        let text = self.syms.spelling(name.name.sym);
        let element = match text.as_str() {
            "int" => Element::Int,
            "str" => Element::Str,
            "bool" => Element::Bool,
            "unit" if !name.list => return Ok(Unit),
            _ => {
                let Some(&id) = self.record_ids.get(&name.name.sym) else {
                    return Err(Diag::error(
                        name.name.span,
                        format!("unknown type `{text}`"),
                    ));
                };
                Element::Record(id)
            }
        };
        Ok(if name.list {
            List(element)
        } else {
            element.item()
        })
    }

    fn compile(mut self) -> Checked<String> {
        self.declarations()?;
        self.functions()?;
        self.main_body()?;
        Ok(self.out.finish())
    }

    fn declarations(&mut self) -> Checked<()> {
        let mut names = HashMap::new();
        for token in self
            .file
            .records
            .iter()
            .map(|r| r.name)
            .chain(self.file.functions.iter().map(|f| f.name))
            .chain(self.file.constants.iter().map(|(name, _)| *name))
        {
            self.check_name(token.sym, token.span)?;
            if let Some(previous) = names.insert(token.sym, token.span) {
                return Err(Diag::error(token.span, "duplicate declaration")
                    .label(previous, "first declared here"));
            }
        }
        self.resolve_record_aliases()?;
        for (i, record) in self.file.records.iter().enumerate() {
            if self.record_ids[&record.name.sym] != i {
                continue;
            }
            self.out.line("typedef struct {");
            if record.fields.is_empty() {
                self.out.line("int unused;");
            }
            for (j, (_, name)) in record.fields.iter().enumerate() {
                let ty = self.resolve(name)?;
                self.out.line(format!("{} f{j};", ty.c()));
            }
            self.out.line(format!("}} R{i};"));
        }
        for i in 0..self.file.constants.len() {
            self.out.line(format!("static list k{i};"));
        }
        Ok(())
    }

    fn resolve_record_aliases(&mut self) -> Checked<()> {
        let mut records = Vec::new();
        for (i, record) in self.file.records.iter().enumerate() {
            let mut fields = Vec::new();
            for (j, (field, name)) in record.fields.iter().enumerate() {
                if record.fields[..j].iter().any(|(f, _)| f.sym == field.sym) {
                    return Err(Diag::error(field.span, "duplicate field"));
                }
                let ty = self.resolve(name)?;
                if matches!(ty, Record(id) if id >= i) {
                    return Err(Diag::error(
                        name.name.span,
                        "stage0 requires nested records to be defined first",
                    ));
                }
                fields.push((field.sym, ty));
            }
            fields.sort_by_cached_key(|(name, _)| self.syms.spelling(*name));
            records.push(fields);
        }

        // Lists can make records mutually recursive. Start with one group and
        // split it until even differences in nested fields have propagated.
        // The first declaration in each group supplies the C field order.
        let mut layouts = vec![0; records.len()];
        loop {
            let mut groups = HashMap::new();
            let mut next = Vec::with_capacity(records.len());
            for (i, fields) in records.iter().enumerate() {
                let key = fields
                    .iter()
                    .map(|&(field, ty)| {
                        let ty = match ty {
                            Record(id) => Record(layouts[id]),
                            List(Element::Record(id)) => List(Element::Record(layouts[id])),
                            other => other,
                        };
                        (field, ty)
                    })
                    .collect::<Vec<_>>();
                next.push(*groups.entry(key).or_insert(i));
            }
            if next == layouts {
                break;
            }
            layouts = next;
        }
        for id in self.record_ids.values_mut() {
            *id = layouts[*id];
        }
        Ok(())
    }

    fn functions(&mut self) -> Checked<()> {
        // Emit prototypes first so mutually recursive parser functions can
        // call one another in either source order.
        let mut signatures = vec![];
        for (id, f) in self.file.functions.iter().enumerate() {
            let mut params = vec![];
            for (i, p) in f.params.iter().enumerate() {
                let pointer = if p.inout { "*" } else { "" };
                params.push(format!("{} {pointer}p{i}", self.resolve(&p.ty)?.c()));
            }
            if params.is_empty() {
                params.push("void".into());
            }
            let signature = format!(
                "static {} fn{id}({})",
                self.resolve(&f.result)?.c(),
                params.join(", ")
            );
            self.out.line(format!("{signature};"));
            signatures.push(signature);
        }
        for (f, signature) in self.file.functions.iter().zip(signatures) {
            self.out.line(format!("{signature} {{"));
            self.scopes.push(HashMap::new());
            for (i, p) in f.params.iter().enumerate() {
                let code = if p.inout {
                    format!("(*p{i})")
                } else {
                    format!("p{i}")
                };
                self.declare(p.name.sym, p.name.span, self.resolve(&p.ty)?, code)?;
            }
            let ty = self.resolve(&f.result)?;
            self.result = Some(ty);
            let mut body = f.body.value.exprs.as_slice();
            let tail = if ty != Unit {
                let Some((last, rest)) = body.split_last() else {
                    return Err(Diag::error(f.body.span, "missing function result"));
                };
                body = rest;
                Some(last)
            } else {
                None
            };
            for expr in body {
                self.statement(expr)?;
            }
            if let Some(last) = tail {
                if matches!(last.kind, ExprKind::Return { .. }) {
                    self.statement(last)?;
                } else {
                    let result = self.expect(last, ty)?;
                    self.out.line(format!("return {result};"));
                }
            } else {
                self.out.line("return 0;");
            }
            self.scopes.pop();
            self.out.line("}");
        }
        self.result = None;
        Ok(())
    }

    fn main_body(&mut self) -> Checked<()> {
        self.out.line("int main(void) {");
        for (i, (_, items)) in self.file.constants.iter().enumerate() {
            for item in items {
                if !matches!(&item.kind, ExprKind::LitConst(d) if matches!(d.kind, LitConstKind::Str { .. }))
                {
                    return Err(Diag::error(item.span, "expected a constant string"));
                }
                let s = self.expect(item, Str)?;
                self.out.line(format!("push(&k{i}, &{s}, sizeof {s});"));
            }
        }
        self.block(&self.file.exprs)?;
        self.out.line("return 0;\n}");
        Ok(())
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
        if self.file.constants.iter().any(|(t, _)| t.sym == name) {
            return Err(Diag::error(span, "cannot bind a visible constant"));
        }
        let scope = self.scopes.last_mut().expect("bindings belong to a scope");
        if let Some(previous) = scope.get(&name) {
            return Err(Diag::error(span, "duplicate binding in this scope")
                .label(previous.declaration, "first declared here"));
        }
        scope.insert(
            name,
            Binding {
                ty,
                code,
                declaration: span,
            },
        );
        Ok(())
    }

    fn field(&self, ty: Type, name: Token) -> Checked<(usize, Type)> {
        if let Record(id) = ty {
            for (i, (field, t)) in self.file.records[id].fields.iter().enumerate() {
                if field.sym == name.sym {
                    return Ok((i, self.resolve(t)?));
                }
            }
        }
        Err(Diag::error(
            name.span,
            format!("unknown field `{}`", self.syms.spelling(name.sym)),
        ))
    }

    fn place(&self, expr: &Expr) -> Checked<Binding> {
        match &expr.kind {
            ExprKind::Ref(name) => {
                let b = self
                    .scopes
                    .iter()
                    .rev()
                    .find_map(|s| s.get(name))
                    .ok_or_else(|| {
                        Diag::error(
                            expr.span,
                            format!("unknown name `{}`", self.syms.spelling(*name)),
                        )
                    })?;
                Ok(Binding {
                    ty: b.ty,
                    code: b.code.clone(),
                    declaration: b.declaration,
                })
            }
            ExprKind::Field(base, name) => {
                let b = self.place(base)?;
                let (i, ty) = self.field(b.ty, *name)?;
                Ok(Binding {
                    ty,
                    code: format!("{}.f{i}", b.code),
                    declaration: b.declaration,
                })
            }
            _ => Err(Diag::error(expr.span, "expected a variable or field")),
        }
    }

    fn expect(&mut self, e: &Expr, ty: Type) -> Checked<String> {
        let v = self.value(e, Some(ty))?;
        Self::check_type(v.ty, e.span, ty)?;
        Ok(v.code)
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

    fn value(&mut self, mut e: &Expr, hint: Option<Type>) -> Checked<Value> {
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

    fn lower_value(&mut self, e: &Expr, hint: Option<Type>) -> Checked<Value> {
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
                if let Some(i) = self.file.constants.iter().position(|(t, _)| t.sym == *name) {
                    (List(Element::Str), format!("k{i}"))
                } else {
                    let b = self.place(e)?;
                    (b.ty, b.code)
                }
            }
            E::Field(base, name) => {
                let v = self.value(base, None)?;
                let (i, ty) = self.field(v.ty, *name)?;
                (ty, format!("{}.f{i}", v.code))
            }
            E::Record(fields) => {
                let Some(Record(id)) = hint else {
                    return Err(Diag::error(e.span, "stage0 needs an expected record type"));
                };
                let mut seen = vec![false; self.file.records[id].fields.len()];
                let result = self.out.temp(Record(id), "{0}");
                for (field, expr) in fields {
                    let (i, ty) = self.field(result.ty, *field)?;
                    if seen[i] {
                        return Err(Diag::error(field.span, "duplicate field"));
                    }
                    seen[i] = true;
                    let code = self.expect(expr, ty)?;
                    self.out.line(format!("{}.f{i} = {code};", result.code));
                }
                if seen.contains(&false) {
                    return Err(Diag::error(e.span, "missing record field"));
                }
                return Ok(result);
            }
            E::List(items) => {
                let Some(List(element)) = hint else {
                    return Err(Diag::error(e.span, "stage0 needs an expected list type"));
                };
                let result = self.out.temp(List(element), "{0}");
                for item in items {
                    let code = self.expect(item, element.item())?;
                    self.out
                        .line(format!("push(&{}, &{code}, sizeof {code});", result.code));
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
                let E::Ref(name) = callee.kind else {
                    return Err(Diag::error(callee.span, "expected a function name"));
                };
                return self.call(name, callee.span, e.span, None, args);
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

    fn infix(&mut self, mut e: &Expr) -> Checked<Value> {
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
                Add | Sub => {
                    Self::check_type(value.ty, span, Int)?;
                    let b = self.expect(rhs, Int)?;
                    let function = if matches!(op.value, Add) {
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

    fn compare(&mut self, first: &Expr, rest: &[(Spanned<CompareOp>, Expr)]) -> Checked<Value> {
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

    fn reserve(&mut self, arg: &Expr) -> Checked<Binding> {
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
        receiver: Option<&Expr>,
        args: &[Expr],
    ) -> Checked<Value> {
        let text = self.syms.spelling(name);
        let saved = self.reserved.len();
        if let Some((id, f)) = self
            .file
            .functions
            .iter()
            .enumerate()
            .find(|(_, f)| f.name.sym == name)
        {
            let mut values = vec![];
            let actual = receiver.into_iter().chain(args);
            if actual.clone().count() != f.params.len() {
                return Err(Diag::error(span, "wrong number of arguments"));
            }
            for (p, arg) in f.params.iter().zip(actual) {
                let ty = self.resolve(&p.ty)?;
                values.push(if p.inout {
                    let b = self.reserve(arg)?;
                    if b.ty != ty {
                        return Err(Diag::error(arg.span, "incompatible inout type"));
                    }
                    format!("&{}", b.code)
                } else {
                    self.expect(arg, ty)?
                });
            }
            self.reserved.truncate(saved);
            let result = self.resolve(&f.result)?;
            return Ok(self
                .out
                .temp(result, format!("fn{id}({})", values.join(", "))));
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
        let v = self.value(base, None)?;
        let s = v.code;
        if text == "len" && args.is_empty() && matches!(v.ty, List(_)) {
            return Ok(self.out.temp(Int, format!("{s}.len")));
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
    fn block(&mut self, exprs: &[Expr]) -> Checked<()> {
        self.scopes.push(HashMap::new());
        for expr in exprs {
            self.statement(expr)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn statement(&mut self, e: &Expr) -> Checked<()> {
        use ExprKind as E;
        match &e.kind {
            E::Bind { pat, init } => {
                let v = self.value(init, None)?;
                if let Pattern::Ident(name) = pat.value {
                    let code = format!("v{}", self.next_id);
                    self.next_id += 1;
                    self.declare(name, pat.span, v.ty, code.clone())?;
                    self.out.line(format!("{} {code} = {};", v.ty.c(), v.code));
                }
            }
            E::Assign { place, op, rhs } => {
                let b = self.place(place)?;
                let code = match op {
                    AssignOp::Set => {
                        let v = self.value(rhs, Some(b.ty))?;
                        if v.ty != b.ty {
                            return Err(Diag::error(
                                rhs.span,
                                "assignment changes the type of the binding",
                            )
                            .label(b.declaration, "declared here"));
                        }
                        v.code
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
                let ty = self
                    .result
                    .ok_or_else(|| Diag::error(e.span, "`return` outside a function"))?;
                let result = match expr {
                    Some(expr) => self.expect(expr, ty)?,
                    None if ty == Unit => "0".into(),
                    _ => return Err(Diag::error(e.span, "missing return value")),
                };
                self.out.line(format!("return {result};"));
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
                    self.scopes.push(HashMap::new());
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
