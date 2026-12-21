use super::*;

impl<'a> Analyzer<'a> {
    // Keep distinct alternatives intact. In particular two different open
    // arguments may have the same visible fields and different storage.
    pub(super) fn join(&mut self, mut types: Vec<Type>) -> Type {
        types.sort();
        types.dedup();
        if types.is_empty() {
            return Unit;
        }
        if types.len() == 1 {
            return types[0];
        }
        if let Some(i) = self.unions.iter().position(|u| u == &types) {
            return Union(i);
        }
        let id = self.unions.len();
        self.out
            .definitions
            .push_str("typedef struct { int tag; union {");
        for (n, t) in types.iter().enumerate() {
            self.out.definitions.push_str(&format!("{} v{n};", t.c()))
        }
        self.out.definitions.push_str(&format!("}}; }} U{id};\n"));
        self.unions.push(types);
        Union(id)
    }

    pub(super) fn wrap(&self, ty: Type, v: &Value) -> String {
        if ty == v.ty {
            return v.code.clone();
        }
        let Union(id) = ty else { unreachable!() };
        let tag = self.unions[id]
            .iter()
            .position(|&x| x == v.ty)
            .expect("a join includes every input type");
        format!("(U{id}){{.tag={tag},.v{tag}={}}}", v.code)
    }

    pub(super) fn inferred_result(&mut self, mut value: Value) -> Value {
        // A view limits reads in the body. Release that restriction on
        // inferred results, including the alternatives of a conditional.
        if let Union(i) = value.ty {
            let parts = self.unions[i].clone();
            if parts.iter().any(|t| matches!(t, View(..))) {
                let ty = self.join(parts.iter().map(|t| t.storage()).collect());
                let result = self.out.temp(ty, "{0}");
                for (n, t) in parts.iter().enumerate() {
                    let v = Value {
                        ty: t.storage(),
                        code: format!("{}.v{n}", value.code),
                    };
                    self.out.line(format!(
                        "if ({}.tag == {n}) {} = {};",
                        value.code,
                        result.code,
                        self.wrap(ty, &v)
                    ));
                }
                return result;
            }
        }
        if let View(i, _) = value.ty {
            value.ty = Record(i)
        }
        value
    }

    pub(super) fn seal_exits(&mut self) -> Type {
        let exit = self.exit.take().expect("a body owns its exits");
        let slot = exit.slot;
        // The interface is fixed across all module exits. Only field 0
        // participates in result inference. Defer packing until all exits
        // have been checked, without moving any evaluation across branches.
        let mut variants = vec![];
        for (_, v) in &exit.returns {
            if exit.module.is_some() {
                let Record(id) = v.ty else { unreachable!() };
                variants.push(self.shapes[id].fields[0].ty);
            } else {
                variants.push(v.ty)
            }
        }
        let result = self.join(variants);
        let ty = if exit.module.is_some() {
            let Record(i) = exit.returns[0].1.ty else {
                unreachable!()
            };
            let mut shape = self.shapes[i].clone();
            shape.fields[0].ty = result;
            self.layout(shape)
        } else {
            result
        };
        for (marker, v) in exit.returns {
            let code = if exit.module.is_some() {
                let Record(i) = v.ty else { unreachable!() };
                let fields = &self.shapes[i].fields;
                let value = Value {
                    ty: fields[0].ty,
                    code: format!("{}.f0", v.code),
                };
                let mut code = format!("out{slot}.f0 = {};\n", self.wrap(result, &value));
                for (n, f) in fields.iter().enumerate().skip(1) {
                    if f.access != Access::Alias {
                        code.push_str(&format!("out{slot}.f{n} = {}.f{n};\n", v.code))
                    }
                }
                format!("{code}goto done{slot};")
            } else {
                format!("return {};", self.wrap(ty, &v))
            };
            self.out.source = self
                .out
                .source
                .replacen(&format!("/* exit {marker} */"), &code, 1);
        }
        ty
    }

    pub(super) fn shared_field(&mut self, id: usize, base: &str, token: Token) -> Checked<Value> {
        let mut alts = vec![];
        for (tag, &variant) in self.unions[id].iter().enumerate() {
            let (n, f) = self.field(variant, token)?;
            if f.access == Access::Alias {
                return Err(Diag::error(token.span, "a type is not a value"));
            }
            alts.push(Value {
                ty: f.ty,
                code: format!("{base}.v{tag}.f{n}"),
            });
        }
        let ty = self.join(alts.iter().map(|v| v.ty).collect());
        let target = self.out.temp(ty, "{0}");
        for (tag, v) in alts.into_iter().enumerate() {
            self.out.line(format!(
                "if ({base}.tag == {tag}) {} = {};",
                target.code,
                self.wrap(ty, &v)
            ));
        }
        Ok(target)
    }

    fn matches_shape(&self, ty: Type, pat: &Pattern) -> bool {
        match pat {
            Pattern::Unit => ty == Unit,
            Pattern::Tuple(fields, open) => {
                let Record(id) = ty.visible() else {
                    return false;
                };
                let shape = &self.shapes[id];
                (*open || (!shape.open && fields.len() == shape.fields.len()))
                    && fields.iter().all(|(k, p)| {
                        self.field(ty, *k)
                            .is_ok_and(|(_, f)| self.matches_shape(f.ty, &p.value))
                    })
            }
            Pattern::Ident(_) | Pattern::Wildcard => true,
            _ => false,
        }
    }

    pub(super) fn structural_match(
        &mut self,
        v: Value,
        arms: &'a [Spanned<MatchArm>],
        span: Span,
    ) -> Checked<()> {
        if let Some(guard) = arms.iter().find_map(|arm| arm.value.guard.as_ref()) {
            return Err(Diag::error(
                guard.span,
                "stage0 does not support guards on tuple patterns",
            ));
        }
        let variants = if let Union(id) = v.ty {
            self.unions[id].clone()
        } else {
            vec![v.ty]
        };
        for (tag, ty) in variants.into_iter().enumerate() {
            let arm = arms
                .iter()
                .find(|a| self.matches_shape(ty, &a.value.pat.value))
                .ok_or_else(|| Diag::error(span, "non-exhaustive match"))?;
            let code = if matches!(v.ty, Union(_)) {
                self.out.line(format!("if ({}.tag == {tag}) {{", v.code));
                format!("{}.v{tag}", v.code)
            } else {
                self.out.line("{");
                v.code.clone()
            };
            self.push();
            self.destructure(&arm.value.pat, Value { ty, code })?;
            self.block(&arm.value.body.value.exprs)?;
            self.scopes.pop();
            self.out.line("}");
        }
        Ok(())
    }
}
