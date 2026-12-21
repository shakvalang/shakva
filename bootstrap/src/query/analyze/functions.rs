use super::*;
use crate::syntax::Function as Decl;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Key(usize, BytePos, Vec<Type>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Exposure {
    Local,
    Export,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Lifetime {
    Call,
    Snapshot,
}

#[derive(Clone)]
pub(super) struct Instance {
    pub id: usize,
    pub result: Option<Type>,
    captures: Vec<Capture>,
}

#[derive(Clone)]
pub(super) struct Capture {
    pub scope: usize,
    pub name: Symbol,
    writes: bool,
}

// A direct call borrows its lexical dependencies. Materializing a value
// instead copies each read-only capture. Follow named calls to a fixed
// point before emitting a prototype, including mutual recursion.
#[derive(Default)]
struct Uses {
    names: Vec<(Symbol, bool)>,
    locals: HashSet<Symbol>,
}
impl Uses {
    fn body(&mut self, body: &Body) {
        let saved = self.locals.clone();
        for e in &body.exprs {
            self.expr(e, false)
        }
        self.locals = saved;
    }
    fn expr(&mut self, e: &Expr, write: bool) {
        use ExprKind as E;
        match &e.kind {
            E::Ref(n) => {
                if !self.locals.contains(n) {
                    self.names.push((*n, write))
                }
            }
            E::Tuple(fields) => {
                for (_, v) in fields {
                    self.expr(v, false)
                }
            }
            E::List(items) => {
                for v in items {
                    self.expr(v, false)
                }
            }
            E::InOut(v) => self.expr(v, true),
            E::Spread(v) | E::Field(v, _) | E::Paren { inner: v } => self.expr(v, write),
            E::Infix { .. } => {
                let mut left = e;
                while let E::Infix { lhs, rhs, .. } = &left.kind {
                    self.expr(rhs, false);
                    left = lhs
                }
                self.expr(left, false)
            }
            E::Index(v, i) => {
                self.expr(v, false);
                self.expr(i, false)
            }
            E::Assign { place, rhs, .. } => {
                self.expr(place, true);
                self.expr(rhs, false)
            }
            E::Bind { pat, init } => {
                self.expr(init, false);
                let mut names = vec![];
                pat.value.names(pat.span, &mut names);
                self.locals.extend(names.iter().map(|t| t.sym));
            }
            E::Compare { first, rest } => {
                self.expr(first, false);
                for (_, v) in rest {
                    self.expr(v, false)
                }
            }
            E::Prefix { rhs, .. } | E::Return { expr: Some(rhs) } => self.expr(rhs, false),
            E::Call { callee, args } => {
                self.expr(callee, false);
                for v in args {
                    self.expr(v, false)
                }
            }
            E::MethodCall {
                receiver,
                name,
                args,
            } => {
                self.expr(receiver, false);
                if !self.locals.contains(&name.value) {
                    self.names.push((name.value, false))
                }
                for v in args {
                    self.expr(v, false)
                }
            }
            E::While { cond, body } => {
                self.expr(cond, false);
                self.body(&body.value)
            }
            E::Loop { body } => self.body(&body.value),
            E::If {
                if_branch,
                elif_branches,
                else_branch,
            } => {
                self.expr(&if_branch.value.cond, false);
                self.body(&if_branch.value.body.value);
                for b in elif_branches {
                    self.expr(&b.value.cond, false);
                    self.body(&b.value.body.value)
                }
                if let Some(b) = else_branch {
                    self.body(&b.value.body.value)
                }
            }
            E::Match { scrutinee, arms } => {
                self.expr(scrutinee, false);
                for a in arms {
                    let saved = self.locals.clone();
                    let mut names = vec![];
                    a.value.pat.value.names(a.value.pat.span, &mut names);
                    self.locals.extend(names.iter().map(|t| t.sym));
                    if let Some(g) = &a.value.guard {
                        self.expr(g, false)
                    }
                    self.body(&a.value.body.value);
                    self.locals = saved;
                }
            }
            E::Lambda(f) => self.function(f),
            E::Module(file) => {
                let saved = self.locals.clone();
                self.locals
                    .extend(file.functions.iter().map(|f| f.name.sym));
                for (key, value) in &file.constants {
                    self.expr(value, false);
                    self.locals.insert(key.sym);
                }
                for e in &file.exprs {
                    self.expr(e, false)
                }
                for f in &file.functions {
                    self.function(f)
                }
                self.locals = saved;
            }
            _ => {}
        }
    }
    fn function(&mut self, f: &Decl) {
        let saved = self.locals.clone();
        let mut names = vec![];
        for p in &f.params {
            p.pattern.value.names(p.pattern.span, &mut names)
        }
        self.locals.extend(names.iter().map(|t| t.sym));
        self.body(&f.body.value);
        self.locals = saved;
    }
}

impl<'a> Analyzer<'a> {
    pub(super) fn captures(&self, f: &'a Decl, level: usize, site: Span) -> Checked<Vec<Capture>> {
        let mut todo = vec![(level, f)];
        let mut visited = HashSet::new();
        let mut captures = BTreeMap::<BytePos, Capture>::new();
        while let Some((index, f)) = todo.pop() {
            if !visited.insert(f.name.span.lo()) {
                continue;
            }
            let mut uses = Uses::default();
            uses.function(f);
            for (name, write) in uses.names {
                for (i, s) in self.scopes[..=index].iter().enumerate().rev() {
                    if let Some(v) = s.vars.get(&name) {
                        captures
                            .entry(v.declaration.lo())
                            .or_insert(Capture {
                                scope: i,
                                name,
                                writes: false,
                            })
                            .writes |= write;
                        break;
                    }
                    if f.name.kind != TokenKind::LBrace
                        && let Some(&span) = s.pending.get(&name)
                    {
                        return Err(Diag::error(
                            site,
                            format!("`{}` is not initialized", self.syms.spelling(name)),
                        )
                        .label(span, "initialized here"));
                    }
                    let n = todo.len();
                    todo.extend(
                        s.functions
                            .iter()
                            .filter(|f| f.name.sym == name)
                            .map(|&f| (i, f)),
                    );
                    if todo.len() != n {
                        break;
                    }
                }
            }
        }
        Ok(captures.into_values().collect())
    }

    pub(super) fn overloads(&self, index: usize, name: Symbol) -> Vec<&'a Decl> {
        self.scopes[index]
            .functions
            .iter()
            .copied()
            .filter(|f| f.name.sym == name)
            .collect()
    }

    pub(super) fn function_value(
        &mut self,
        index: usize,
        name: Symbol,
        site: Span,
        hint: Option<Type>,
        exposure: Exposure,
    ) -> Checked<Value> {
        let mut functions = self.overloads(index, name);
        if exposure == Exposure::Export {
            functions.retain(|f| {
                self.exit
                    .as_ref()
                    .and_then(|v| v.module)
                    .is_some_and(|(file, _)| file.public.contains(&f.name))
            })
        }
        if functions.len() == 1 {
            return self.closure(index, functions[0], site, hint);
        }
        let mut values = vec![];
        for f in functions {
            values.push(self.closure(index, f, site, hint)?)
        }
        if let Some(want) = hint
            && let Some(v) = values.iter().find(|v| v.ty == want)
        {
            return Ok(v.clone());
        }
        if exposure == Exposure::Local {
            return Err(Diag::error(
                site,
                "an overloaded function needs an expected signature",
            ));
        }
        let types = values.iter().map(|v| v.ty).collect::<Vec<_>>();
        let i = if let Some(i) = self.overloads.iter().position(|v| v == &types) {
            i
        } else {
            let i = self.overloads.len();
            self.out.definitions.push_str("typedef struct {");
            for (n, t) in types.iter().enumerate() {
                self.out.definitions.push_str(&format!("{} f{n};", t.c()))
            }
            self.out.definitions.push_str(&format!("}} O{i};\n"));
            self.overloads.push(types);
            i
        };
        let items = values
            .into_iter()
            .map(|v| v.code)
            .collect::<Vec<_>>()
            .join(", ");
        Ok(self.out.temp(Overload(i), format!("{{{items}}}")))
    }

    pub(super) fn named(&self, name: Symbol) -> Option<(usize, &'a Decl)> {
        for (i, s) in self.scopes.iter().enumerate().rev() {
            if s.vars.contains_key(&name) {
                break;
            }
            if let Some(&f) = s.functions.iter().find(|f| f.name.sym == name) {
                return Some((i, f));
            }
        }
        None
    }

    pub(super) fn params(&mut self, index: usize, f: &'a Decl) -> Checked<Vec<(bool, Type)>> {
        let tail = self.scopes.split_off(index + 1);
        let mut params = vec![];
        for p in &f.params {
            let ty = if let Some(t) = &p.ty {
                self.resolve(t)?
            } else {
                Int
            };
            params.push((p.inout, ty))
        }
        self.scopes.extend(tail);
        Ok(params)
    }

    pub(super) fn specialized(&self, index: usize, f: &Decl) -> bool {
        self.instances
            .keys()
            .any(|k| k.0 == self.scopes[index].id && k.1 == f.name.span.lo())
    }

    pub(super) fn build(
        &mut self,
        index: usize,
        f: &'a Decl,
        params: &[(bool, Type)],
        site: Span,
    ) -> Checked<Instance> {
        let key = Key(
            self.scopes[index].id,
            f.name.span.lo(),
            params.iter().map(|p| p.1).collect(),
        );
        if let Some(v) = self.instances.get(&key) {
            if v.result.is_none() {
                return Err(Diag::error(
                    site,
                    "recursive functions require a result type",
                ));
            }
            return Ok(v.clone());
        }
        if self.value_depth >= MAX_DEPTH {
            return Err(Diag::error(site, "stage0 nesting limit exceeded"));
        }
        let captures = self.captures(f, index, site)?;
        let saved = self.scopes.clone();
        self.scopes.truncate(index + 1);
        let hint = f.result.as_ref().map(|r| self.resolve(r)).transpose()?;
        let id = self.fresh();
        let mut instance = Instance {
            id,
            result: hint,
            captures,
        };
        self.instances.insert(key.clone(), instance.clone());
        let mut env = String::new();
        for (n, c) in instance.captures.iter().enumerate() {
            let v = self.scopes[c.scope]
                .vars
                .get_mut(&c.name)
                .expect("a capture has a lexical binding");
            env.push_str(&format!("{} *f{n};", v.ty.c()));
            v.code = format!("(*((E{id} *)env)->f{n})");
        }
        if !env.is_empty() {
            self.out
                .definitions
                .push_str(&format!("typedef struct {{ {env} }} E{id};\n"))
        }
        let saved_code = std::mem::take(&mut self.out.source);
        let mut args = "void *env".to_string();
        self.push();
        for (i, (&(mode, ty), p)) in params.iter().zip(&f.params).enumerate() {
            args.push_str(&format!(", {} {}p{i}", ty.c(), if mode { "*" } else { "" }));
            let code = if mode {
                format!("(*p{i})")
            } else {
                format!("p{i}")
            };
            let ty = if let Record(id) = ty
                && self.shapes[id].open
            {
                Row(id, i)
            } else {
                ty
            };
            if let Pattern::Ident(name) = p.pattern.value {
                self.declare(name, p.pattern.span, ty, code)?;
                self.scope()
                    .vars
                    .get_mut(&name)
                    .expect("a parameter was just declared")
                    .borrowed = mode;
            } else {
                self.destructure(&p.pattern, Value { ty, code })?;
            }
        }
        let reserved = std::mem::take(&mut self.reserved);
        let loops = std::mem::take(&mut self.loop_depth);
        let outer = self.exit.replace(Exit {
            module: None,
            hint,
            returns: vec![],
            slot: id,
        });
        self.finish_body(&f.body.value.exprs, f.body.span)?;
        let result = self.seal_exits();
        let proto = format!("static {} fn{id}({args})", result.c());
        self.out.definitions.push_str(&format!("{proto};\n"));
        let body = std::mem::replace(&mut self.out.source, saved_code);
        self.out
            .functions
            .push_str(&format!("{proto} {{\n{body}}}\n"));
        self.scopes = saved;
        self.loop_depth = loops;
        self.exit = outer;
        self.reserved = reserved;
        instance.result = Some(result);
        self.instances.insert(key, instance.clone());
        Ok(instance)
    }

    pub(super) fn environment(
        &self,
        instance: &Instance,
        lifetime: Lifetime,
        span: Span,
    ) -> Checked<String> {
        if instance.captures.is_empty() {
            return Ok("NULL".into());
        }
        let mut fields = vec![];
        for c in &instance.captures {
            let b = &self.scopes[c.scope].vars[&c.name];
            let code = &b.code;
            if lifetime == Lifetime::Call
                && c.writes
                && self.reserved.iter().any(|path| {
                    path == code || path.strip_prefix(code).is_some_and(|s| s.starts_with('.'))
                })
            {
                return Err(Diag::error(
                    span,
                    "mutable capture overlaps an inout argument",
                ));
            }
            if lifetime == Lifetime::Snapshot {
                if c.writes || b.borrowed || b.public_variable {
                    return Err(Diag::error(span, "mutable capture may escape")
                        .label(b.declaration, "captured here"));
                }
                fields.push(format!("snapshot(&{code}, sizeof {code})"));
            } else {
                fields.push(format!("&{code}"));
            }
        }
        let id = instance.id;
        let env = format!("&(E{id}){{{}}}", fields.join(", "));
        Ok(if lifetime == Lifetime::Snapshot {
            format!("snapshot({env}, sizeof(E{id}))")
        } else {
            env
        })
    }

    // A closure bound locally can borrow as long as every use is a
    // direct call. Value reads, re-export and inout forwarding are rejected.
    pub(super) fn local_closure(&mut self, f: &'a Decl, span: Span) -> Checked<(Value, bool)> {
        let index = self.scopes.len() - 1;
        let params = self.params(index, f)?;
        let instance = self.build(index, f, &params, span)?;
        let borrowed = instance
            .captures
            .iter()
            .any(|c| c.writes || self.scopes[c.scope].vars[&c.name].borrowed);
        let env = self.environment(
            &instance,
            if borrowed {
                Lifetime::Call
            } else {
                Lifetime::Snapshot
            },
            span,
        )?;
        let ty = self.signature(
            params,
            instance.result.expect("a compiled function has a result"),
        );
        Ok((
            self.out.temp(ty, format!("{{fn{}, {env}}}", instance.id)),
            borrowed,
        ))
    }

    pub(super) fn closure(
        &mut self,
        index: usize,
        f: &'a Decl,
        span: Span,
        hint: Option<Type>,
    ) -> Checked<Value> {
        let mut params = self.params(index, f)?;
        if let Some(Function(i)) = hint {
            for ((p, decl), want) in params
                .iter_mut()
                .zip(&f.params)
                .zip(&self.signatures[i].params)
            {
                if decl.ty.is_none() {
                    p.1 = want.1
                }
            }
        }
        let instance = self.build(index, f, &params, span)?;
        let env = self.environment(&instance, Lifetime::Snapshot, span)?;
        let ty = self.signature(
            params,
            instance.result.expect("a compiled function has a result"),
        );
        Ok(self.out.temp(ty, format!("{{fn{}, {env}}}", instance.id)))
    }
}
