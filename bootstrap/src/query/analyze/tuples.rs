use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Access {
    Variable,
    LocalClosure,
    Function,
    Constant(super::bodies::Constant),
    Alias,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub name: Symbol,
    pub ty: Type,
    pub access: Access,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Shape {
    pub fields: Vec<Field>,
    pub open: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Signature {
    pub params: Vec<(bool, Type)>,
    pub result: Type,
}

impl Type {
    pub(super) fn visible(self) -> Self {
        if let View(_, i) | Row(i, _) = self {
            Record(i)
        } else {
            self
        }
    }
    pub(super) fn storage(self) -> Self {
        if let View(i, _) | Row(i, _) = self {
            Record(i)
        } else {
            self
        }
    }
}

impl<'a> Analyzer<'a> {
    pub(super) fn signature(&mut self, params: Vec<(bool, Type)>, result: Type) -> Type {
        let sig = Signature { params, result };
        if let Some(i) = self.signatures.iter().position(|v| v == &sig) {
            return Function(i);
        }
        let i = self.signatures.len();
        let mut args = "void *".to_string();
        for &(mode, ty) in &sig.params {
            args.push_str(&format!(", {}{}", ty.c(), if mode { " *" } else { "" }));
        }
        self.out.definitions.push_str(&format!(
            "typedef struct {{ {} (*call)({args}); void *env; }} F{i};\n",
            result.c()
        ));
        self.signatures.push(sig);
        Function(i)
    }

    pub(super) fn resolve(&mut self, t: &'a TypeName) -> Checked<Type> {
        match t {
            TypeName::Union(parts) => {
                let alternatives = parts
                    .iter()
                    .map(|t| self.resolve(t))
                    .collect::<Checked<_>>()?;
                Ok(self.join(alternatives))
            }
            TypeName::List(inner) => {
                let ty = if let TypeName::Name(name, path) = inner.as_ref()
                    && path.is_empty()
                    && let Some(&(_, _, id)) =
                        self.resolving.iter().rev().find(|(_, s, _)| *s == name.sym)
                {
                    Record(id)
                } else {
                    self.resolve(inner)?
                };
                Ok(List(match ty {
                    Record(id) => Element::Record(id),
                    Str => Element::Str,
                    Int => Element::Int,
                    Bool => Element::Bool,
                    _ => {
                        return Err(Diag::error(
                            self.type_site(t),
                            "unsupported list element type",
                        ));
                    }
                }))
            }
            TypeName::Name(name, path) => {
                if !path.is_empty() {
                    let mut ty = self.place_name(name.sym, name.span)?.ty;
                    for (n, &field) in path.iter().enumerate() {
                        let (_, f) = self.field(ty, field)?;
                        if (n + 1 == path.len()) != (f.access == Access::Alias) {
                            return Err(Diag::error(field.span, "expected a public type"));
                        }
                        ty = f.ty;
                    }
                    return Ok(ty);
                }
                let text = self.syms.spelling(name.sym);
                match text.as_str() {
                    "int" => Ok(Int),
                    "bool" => Ok(Bool),
                    "str" => Ok(Str),
                    "unit" => Ok(Unit),
                    _ => self.alias(*name),
                }
            }
            TypeName::Function(params, result) => {
                let params = params
                    .iter()
                    .map(|(mode, t)| Ok((*mode, self.resolve(t)?)))
                    .collect::<Checked<_>>()?;
                let result = self.resolve(result)?;
                Ok(self.signature(params, result))
            }
            TypeName::Tuple(fields, open) => {
                if fields.is_empty() && !open {
                    return Ok(Unit);
                }
                let mut shape = Shape {
                    open: *open,
                    ..Shape::default()
                };
                self.push();
                for (key, member) in fields {
                    if let Member::Alias(ty) = member {
                        self.scope().aliases.insert(key.sym, ty);
                    }
                }
                for (key, member) in fields {
                    let (ty, access) = match member {
                        Member::Field(t) => (self.resolve(t)?, Access::Variable),
                        Member::Alias(_) => (self.alias(*key)?, Access::Alias),
                        Member::Function(t) => (self.resolve(t)?, Access::Function),
                        Member::Constant(e) => {
                            let k = self.constant_key(e)?;
                            (self.value(e, None)?.ty, Access::Constant(k))
                        }
                    };
                    if shape.fields.iter().any(|f| f.name == key.sym) {
                        return Err(Diag::error(key.span, "duplicate field"));
                    }
                    shape.fields.push(Field {
                        name: key.sym,
                        ty,
                        access,
                    })
                }
                self.scopes.pop();
                Ok(self.layout(shape))
            }
        }
    }

    fn type_site(&self, ty: &TypeName) -> Span {
        match ty {
            TypeName::Name(t, _) => t.span,
            TypeName::Union(parts) => self.type_site(&parts[0]),
            TypeName::List(t) | TypeName::Function(_, t) => self.type_site(t),
            TypeName::Tuple(fields, _) => fields
                .first()
                .map_or_else(|| Span::empty(0.into()), |f| f.0.span),
        }
    }

    pub(super) fn alias(&mut self, name: Token) -> Checked<Type> {
        let Some(index) = self
            .scopes
            .iter()
            .rposition(|s| s.aliases.contains_key(&name.sym))
        else {
            return Err(Diag::error(
                name.span,
                format!("unknown type `{}`", self.syms.spelling(name.sym)),
            ));
        };
        if let Some(&ty) = self.scopes[index].resolved.get(&name.sym) {
            return Ok(ty);
        }
        if self.resolving.len() >= MAX_DEPTH
            || self
                .resolving
                .iter()
                .any(|&(i, s, _)| i == index && s == name.sym)
        {
            return Err(Diag::error(
                name.span,
                "recursive type requires a list indirection",
            ));
        }
        // Reserve an identity for recursive list elements. The completed
        // layout is interned structurally, including recursive list links.
        let slot = self.shapes.len();
        self.shapes.push(Shape::default());
        self.resolving.push((index, name.sym, slot));
        let ty = self.scopes[index].aliases[&name.sym];
        let tail = self.scopes.split_off(index + 1);
        let value = self.resolve(ty)?;
        self.scopes.extend(tail);
        self.resolving.pop();
        if value == List(Element::Record(slot)) {
            return Err(Diag::error(
                name.span,
                "recursive lists require a tuple element",
            ));
        }
        if let Record(id) = value {
            for shape in &mut self.shapes {
                for field in &mut shape.fields {
                    if field.ty == List(Element::Record(slot)) {
                        field.ty = List(Element::Record(id))
                    }
                }
            }
        }
        self.scopes[index].resolved.insert(name.sym, value);
        Ok(value)
    }

    pub(super) fn layout(&mut self, mut shape: Shape) -> Type {
        shape
            .fields
            .sort_by_cached_key(|f| self.syms.spelling(f.name));
        let id = self.shapes.len();
        let pending = self.resolving.last().map(|v| v.2);
        // A self-recursive list may use a fresh provisional number on each
        // declaration of the same structural type.
        for (i, s) in self.shapes.iter().enumerate() {
            if self.resolving.iter().any(|v| v.2 == i) {
                continue;
            }
            if s.open == shape.open
                && s.fields.len() == shape.fields.len()
                && s.fields.iter().zip(&shape.fields).all(|(a, b)| {
                    a == b
                        || (a.name == b.name
                            && a.access == b.access
                            && a.ty == List(Element::Record(i))
                            && pending.is_some_and(|p| b.ty == List(Element::Record(p))))
                })
            {
                return Record(i);
            }
        }
        let mut def = "typedef struct {\n".to_string();
        let mut empty = true;
        for (j, f) in shape.fields.iter().enumerate() {
            if f.access != Access::Alias {
                empty = false;
                def.push_str(&format!("{} f{j};\n", f.ty.c()));
            }
        }
        if empty {
            def.push_str("int unused;\n")
        }
        self.out.definitions.push_str(&format!("{def}}} R{id};\n"));
        self.shapes.push(shape);
        Record(id)
    }

    pub(super) fn accepts(&self, expected: Type, actual: Type) -> bool {
        if expected == actual || expected == actual.visible() {
            return true;
        }
        if let Union(i) = expected {
            return self.unions[i].contains(&actual);
        }
        let (Record(e), Record(a)) = (expected, actual.visible()) else {
            return false;
        };
        let (want, have) = (&self.shapes[e], &self.shapes[a]);
        (want.open || (!have.open && want.fields.len() == have.fields.len()))
            && want.fields.iter().all(|w| {
                have.fields.iter().any(|h| {
                    h.name == w.name
                        && w.ty == h.ty
                        && (w.access == h.access
                            || w.access == Access::Function && h.access != Access::Alias)
                })
            })
    }

    pub(super) fn field(&self, ty: Type, name: Token) -> Checked<(usize, Field)> {
        if let (Record(i), Record(j)) = (ty.visible(), ty.storage())
            && let Some(f) = self.shapes[i].fields.iter().find(|f| f.name == name.sym)
            && let Some(pos) = self.shapes[j]
                .fields
                .iter()
                .position(|f| f.name == name.sym)
        {
            return Ok((pos, f.clone()));
        }
        Err(Diag::error(
            name.span,
            format!("unknown field `{}`", self.syms.spelling(name.sym)),
        ))
    }

    pub(super) fn tuple(&mut self, items: Vec<(Field, String)>) -> Value {
        if items.is_empty() {
            return self.out.temp(Unit, "0");
        }
        let ty = self.layout(Shape {
            fields: items.iter().map(|v| v.0.clone()).collect(),
            open: false,
        });
        let Record(id) = ty else { unreachable!() };
        let result = self.out.temp(ty, "{0}");
        for (field, code) in items {
            if field.access == Access::Alias {
                continue;
            }
            let i = self.shapes[id]
                .fields
                .iter()
                .position(|f| f.name == field.name)
                .expect("a tuple contains its initializer fields");
            self.out.line(format!("{}.f{i} = {code};", result.code));
        }
        result
    }

    pub(super) fn literal_tuple(
        &mut self,
        items: &'a [(Token, Expr)],
        hint: Option<Type>,
    ) -> Checked<Value> {
        let mut fields = vec![];
        let mut seen = HashSet::new();
        for (key, e) in items {
            if !seen.insert(key.sym) {
                return Err(Diag::error(key.span, "duplicate field"));
            }
            let expected = hint.and_then(|t| self.field(t, *key).ok().map(|v| v.1.ty));
            let value = self.value(e, expected)?;
            fields.push((
                Field {
                    name: key.sym,
                    ty: value.ty,
                    access: Access::Variable,
                },
                value.code,
            ));
        }
        Ok(self.tuple(fields))
    }

    pub(super) fn destructure(&mut self, pat: &Spanned<Pattern>, v: Value) -> Checked<()> {
        match &pat.value {
            Pattern::Ident(name) => {
                let code = format!("v{}", self.fresh());
                self.declare(*name, pat.span, v.ty, code.clone())?;
                self.out.line(format!("{} {code} = {};", v.ty.c(), v.code));
            }
            Pattern::Unit => Self::check_type(v.ty, pat.span, Unit)?,
            Pattern::Wildcard => {}
            Pattern::Tuple(fields, open) => {
                let Record(id) = v.ty.visible() else {
                    return Err(Diag::error(pat.span, "expected a tuple"));
                };
                let mut seen = HashSet::new();
                for (token, p) in fields {
                    if !seen.insert(token.sym) {
                        return Err(Diag::error(token.span, "duplicate field"));
                    }
                    let (i, f) = self.field(v.ty, *token)?;
                    if f.access == Access::Alias {
                        return Err(Diag::error(token.span, "a type is not a value"));
                    }
                    self.destructure(
                        p,
                        Value {
                            ty: f.ty,
                            code: format!("{}.f{i}", v.code),
                        },
                    )?;
                }
                if !*open && (self.shapes[id].open || fields.len() != self.shapes[id].fields.len())
                {
                    return Err(Diag::error(
                        pat.span,
                        "tuple pattern requires the exact shape or trailing `...`",
                    ));
                }
            }
            _ => return Err(Diag::error(pat.span, "unsupported binding pattern")),
        }
        Ok(())
    }
}
