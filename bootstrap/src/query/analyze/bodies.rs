use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Completion {
    Explicit,
    Fallthrough,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Constant {
    Integer(i64),
    Boolean(bool),
    String(Symbol),
    List(Vec<Constant>),
    Lambda(BytePos),
}

impl<'a> Analyzer<'a> {
    pub(super) fn constant_key(&self, e: &'a Expr) -> Checked<Constant> {
        use ExprKind as E;
        Ok(match &e.kind {
            E::LitConst(d) if matches!(d.kind, LitConstKind::Str { .. }) => Constant::String(d.sym),
            E::LitConst(d) => {
                Constant::Integer(self.syms.spelling(d.sym).parse().map_err(|_| {
                    Diag::error(
                        e.span,
                        "integer literal exceeds the stage0 signed 64-bit limit",
                    )
                })?)
            }
            E::Paren { inner } => self.constant_key(inner)?,
            E::Infix { .. } => {
                let mut left = e;
                let mut ops = vec![];
                while let E::Infix { lhs, op, rhs } = &left.kind {
                    ops.push((op, rhs));
                    left = lhs
                }
                let Constant::Integer(mut n) = self.constant_key(left)? else {
                    return Err(Diag::error(left.span, "expected a constant integer"));
                };
                for (op, rhs) in ops.into_iter().rev() {
                    let Constant::Integer(r) = self.constant_key(rhs)? else {
                        return Err(Diag::error(rhs.span, "expected a constant integer"));
                    };
                    n = match op.value {
                        InfixOp::Add => n.checked_add(r),
                        InfixOp::Sub => n.checked_sub(r),
                        InfixOp::Mul => n.checked_mul(r),
                        _ => return Err(Diag::error(op.span, "unsupported constant operator")),
                    }
                    .ok_or_else(|| {
                        Diag::error(op.span, "constant exceeds the stage0 signed 64-bit limit")
                    })?;
                }
                Constant::Integer(n)
            }
            E::Bool(v) => Constant::Boolean(*v),
            E::List(values) => Constant::List(
                values
                    .iter()
                    .map(|e| self.constant_key(e))
                    .collect::<Checked<_>>()?,
            ),
            E::Ref(n)
                if let Some(b) = self.lookup(*n)
                    && let Access::Constant(k) = &b.access =>
            {
                k.clone()
            }
            E::Lambda(f) => {
                let deps = self.captures(f, self.scopes.len() - 1, e.span)?;
                if deps.iter().any(|c| {
                    !matches!(
                        self.scopes[c.scope].vars[&c.name].access,
                        Access::Constant(_)
                    )
                }) {
                    return Err(Diag::error(
                        e.span,
                        "a constant function cannot capture runtime state",
                    ));
                }
                Constant::Lambda(e.span.lo())
            }
            _ => return Err(Diag::error(e.span, "expected a compile-time constant")),
        })
    }

    pub(super) fn module(&mut self, file: &'a ShakvaFile) -> Checked<Value> {
        self.push();
        let index = self.scopes.len() - 1;
        let slot = self.fresh();
        let outer = self.exit.replace(Exit {
            module: Some((file, index)),
            hint: None,
            returns: vec![],
            slot,
        });
        let loops = std::mem::take(&mut self.loop_depth);
        let start = self.out.source.len();
        let mut names = HashMap::new();
        for token in file
            .aliases
            .iter()
            .map(|v| v.0)
            .chain(file.constants.iter().map(|v| v.0))
        {
            self.check_name(token.sym, token.span)?;
            if let Some(previous) = names.insert(token.sym, token.span) {
                return Err(Diag::error(token.span, "duplicate declaration")
                    .label(previous, "first declared here"));
            }
        }
        for (t, ty) in &file.aliases {
            self.scope().aliases.insert(t.sym, ty);
        }
        for f in &file.functions {
            self.check_name(f.name.sym, f.name.span)?;
            if names.contains_key(&f.name.sym) {
                return Err(Diag::error(f.name.span, "duplicate declaration"));
            }
            self.scope().functions.push(f)
        }
        for f in &file.functions {
            names.insert(f.name.sym, f.name.span);
        }
        let mut locals = vec![];
        for e in &file.exprs {
            if let ExprKind::Bind { pat, .. } = &e.kind {
                pat.value.names(pat.span, &mut locals)
            }
        }
        for t in locals {
            if let Some(&first) = names.get(&t.sym) {
                return Err(Diag::error(t.span, "duplicate declaration")
                    .label(first, "first declared here"));
            }
            self.scope().pending.entry(t.sym).or_insert(t.span);
        }
        for (t, e) in &file.constants {
            let key = self.constant_key(e)?;
            let v = if let Constant::Integer(n) = key {
                self.out.temp(
                    Int,
                    if n == i64::MIN {
                        "INT64_MIN".into()
                    } else {
                        format!("INT64_C({n})")
                    },
                )
            } else {
                self.value(e, None)?
            };
            self.declare(t.sym, t.span, v.ty, v.code)?;
            self.scope().vars.get_mut(&t.sym).unwrap().access = Access::Constant(key);
        }
        self.finish_body(
            &file.exprs,
            file.public
                .first()
                .map_or_else(|| Span::empty(0.into()), |t| t.span),
        )?;
        // Unused declarations still need diagnostics.
        for (key, _) in &file.aliases {
            self.alias(*key)?;
        }
        let mut signatures = HashMap::new();
        for f in &file.functions {
            let params = self.params(index, f)?;
            let key = (f.name.sym, params.iter().map(|p| p.1).collect::<Vec<_>>());
            if let Some(previous) = signatures.insert(key, f.name.span) {
                return Err(
                    Diag::error(f.name.span, "duplicate parameter types in overload")
                        .label(previous, "first declared here"),
                );
            }
            if !self.specialized(index, f) {
                self.build(index, f, &params, f.name.span)?;
            }
        }
        let ty = self.seal_exits();
        self.out
            .source
            .insert_str(start, &format!("{} out{slot}; {{\n", ty.c()));
        self.out.line(format!("}} done{slot}: ;"));
        self.scopes.pop();
        self.exit = outer;
        self.loop_depth = loops;
        Ok(Value {
            ty,
            code: format!("out{slot}"),
        })
    }

    pub(super) fn finish_body(&mut self, exprs: &'a [Expr], body: Span) -> Checked<()> {
        let hint = self.exit.as_ref().and_then(|e| e.hint);
        let mut last = None;
        for (i, e) in exprs.iter().enumerate() {
            if Self::returns(e) {
                self.statement(e)?;
                return Ok(());
            }
            if i + 1 == exprs.len() && hint != Some(Unit) && Self::produces_value(e) {
                last = Some(self.value(e, hint)?);
            } else {
                self.statement(e)?;
            }
        }
        let span = exprs.last().map_or(body, |e| e.span);
        self.complete(
            last.unwrap_or(Value {
                ty: Unit,
                code: "0".into(),
            }),
            span,
            Completion::Fallthrough,
        )
    }

    fn returns(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Return { .. } => true,
            ExprKind::If {
                if_branch,
                elif_branches,
                else_branch: Some(other),
            } => std::iter::once(&if_branch.value.body)
                .chain(elif_branches.iter().map(|b| &b.value.body))
                .chain(std::iter::once(&other.value.body))
                .all(|b| b.value.exprs.iter().any(Self::returns)),
            _ => false,
        }
    }

    fn produces_value(e: &'a Expr) -> bool {
        use ExprKind as E;
        !matches!(
            e.kind,
            E::Bind { .. }
                | E::Assign { .. }
                | E::While { .. }
                | E::Loop { .. }
                | E::Return { .. }
                | E::Break { .. }
                | E::Continue
                | E::Match { .. }
                | E::If {
                    else_branch: None,
                    ..
                }
        )
    }

    pub(super) fn complete(
        &mut self,
        mut v: Value,
        span: Span,
        completion: Completion,
    ) -> Checked<()> {
        let exit = self
            .exit
            .as_ref()
            .expect("a file or function owns every exit");
        let (module, hint) = (exit.module, exit.hint);
        if let Some((file, index)) = module {
            let tail = self.scopes.split_off(index + 1);
            let mut fields = vec![(
                Field {
                    name: self.syms.intern("0"),
                    access: Access::Variable,
                    ty: v.ty,
                },
                v.code,
            )];
            let mut exported = HashSet::new();
            for &t in &file.public {
                if !exported.insert(t.sym) {
                    continue;
                }
                let name = t.sym;
                let (ty, access, code) = if let Some(b) = self.scopes[index].vars.get(&name) {
                    if b.access == Access::LocalClosure {
                        return Err(Diag::error(t.span, "mutable capture may escape"));
                    }
                    (b.ty, b.access.clone(), b.code.clone())
                } else if self.scopes[index].aliases.contains_key(&name) {
                    (self.alias(t)?, Access::Alias, String::new())
                } else if self.scopes[index]
                    .functions
                    .iter()
                    .any(|f| f.name.sym == name)
                {
                    let site = if completion == Completion::Fallthrough {
                        t.span
                    } else {
                        span
                    };
                    let fun = self.function_value(index, name, site, None, Exposure::Export)?;
                    (fun.ty, Access::Function, fun.code)
                } else {
                    return Err(Diag::error(
                        span,
                        format!(
                            "public binding `{}` is not initialized",
                            self.syms.spelling(name)
                        ),
                    )
                    .label(t.span, "declared here"));
                };
                fields.push((Field { name, ty, access }, code));
            }
            v = self.tuple(fields);
            self.scopes.extend(tail);
        } else {
            if let Some(expected) = hint {
                v = self.coerce(v, expected, span)?;
            } else {
                v = self.inferred_result(v)
            }
        }
        let marker = self.fresh();
        self.out.line(format!("/* exit {marker} */"));
        self.exit
            .as_mut()
            .expect("an exit belongs to its enclosing body")
            .returns
            .push((marker, v));
        Ok(())
    }

    pub(super) fn coerce(&mut self, v: Value, ty: Type, span: Span) -> Checked<Value> {
        if v.ty == ty {
            return Ok(v);
        }
        if let Union(id) = ty
            && self.unions[id].contains(&v.ty)
        {
            return Ok(self.out.temp(ty, self.wrap(ty, &v)));
        }
        if self.accepts(ty, v.ty)
            && let Record(id) = ty
            && let Record(actual) = v.ty.storage()
        {
            let out = self.out.temp(ty, "{0}");
            for (i, field) in self.shapes[id].fields.iter().enumerate() {
                if field.access == Access::Alias {
                    continue;
                }
                let pos = self.shapes[actual]
                    .fields
                    .iter()
                    .position(|f| field.name == f.name)
                    .unwrap();
                self.out
                    .line(format!("{}.f{i} = {}.f{pos};", out.code, v.code));
            }
            return Ok(out);
        }
        Self::check_type(v.ty, span, ty)?;
        Ok(v)
    }

    pub(super) fn if_value(&mut self, e: &'a Expr, hint: Option<Type>) -> Checked<Value> {
        let ExprKind::If {
            if_branch,
            elif_branches,
            else_branch: Some(other),
        } = &e.kind
        else {
            return Err(Diag::error(e.span, "expected an else branch"));
        };
        let start = self.out.source.len();
        let id = self.fresh();
        let mut branches = vec![];
        let mut count = 0;
        for (cond, body) in
            std::iter::once((Some(if_branch.value.cond.as_ref()), &if_branch.value.body))
                .chain(
                    elif_branches
                        .iter()
                        .map(|b| (Some(&b.value.cond), &b.value.body)),
                )
                .chain(std::iter::once((None, &other.value.body)))
        {
            if let Some(c) = cond {
                let test = self.expect(c, Bool)?;
                self.out.line(format!("if ({test}) {{"));
                count += 1;
            }
            self.push();
            let exprs = &body.value.exprs;
            if let Some((last, rest)) = exprs.split_last()
                && Self::produces_value(last)
            {
                for x in rest {
                    self.statement(x)?
                }
                let mut value = self.value(last, hint)?;
                if let Some(ty) = hint {
                    value = self.coerce(value, ty, last.span)?
                }
                branches.push((self.out.source.len(), value));
            } else {
                for x in exprs {
                    self.statement(x)?
                }
                if !exprs
                    .last()
                    .is_some_and(|x| matches!(x.kind, ExprKind::Return { .. }))
                {
                    if let Some(ty) = hint {
                        Self::check_type(Unit, body.span, ty)?
                    }
                    branches.push((
                        self.out.source.len(),
                        Value {
                            ty: Unit,
                            code: "0".into(),
                        },
                    ));
                }
            }
            self.scopes.pop();
            if cond.is_some() {
                self.out.line("} else {")
            }
        }
        for _ in 0..count {
            self.out.line("}")
        }
        let ty = self.join(branches.iter().map(|v| v.1.ty).collect());
        for (pos, value) in branches.into_iter().rev() {
            let code = self.wrap(ty, &value);
            self.out
                .source
                .insert_str(pos, &format!("branch{id} = {code};\n"));
        }
        self.out
            .source
            .insert_str(start, &format!("{} branch{id};\n", ty.c()));
        Ok(Value {
            ty,
            code: format!("branch{id}"),
        })
    }
}
