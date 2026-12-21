use crate::{
    ci::CompilerInstance,
    diag::Diag,
    source_file::{SourceFile, Span},
    symbol::{Symbol, SymbolInterner},
    syntax::*,
};
use std::collections::HashMap;

pub(crate) enum Statement {
    Bind(usize, Value),
    Discard(Value),
    Assign(usize, Value),
    Print(Output, Integer),
    Break,
    Loop(Vec<Statement>),
    MatchScalar {
        scalar: Scalar,
        eof: Vec<Statement>,
        guarded: Vec<(Boolean, ScalarArm)>,
        fallback: ScalarArm,
    },
    While(Boolean, Vec<Statement>),
}

pub(crate) struct ScalarArm {
    pub(super) binding: Option<usize>,
    pub(super) body: Vec<Statement>,
}

pub(crate) enum Boolean {
    Local(usize),
    AsciiDigit(StrValue),
    Less(Integer, Integer),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Type {
    Bool,
    Int,
    Str,
    Scalar,
}

pub(crate) enum Value {
    Bool(Boolean),
    Int(Integer),
    Str(StrValue),
    Scalar(Scalar),
}

// The lexer distinguishes a single scalar from unit at EOF.
pub(crate) enum Scalar {
    At(StrValue, Integer),
    Local(usize),
}

impl Value {
    fn ty(&self) -> Type {
        match self {
            Self::Bool(_) => Type::Bool,
            Self::Int(_) => Type::Int,
            Self::Str(_) => Type::Str,
            Self::Scalar(_) => Type::Scalar,
        }
    }
}

pub(crate) enum StrValue {
    Literal(String),
    Local(usize),
}

pub(crate) enum Integer {
    ByteLen(StrValue),
    Literal(i64),
    Local(usize),
    Add(Box<Integer>, Box<Integer>),
}

pub(crate) enum Output {
    Print,
    Println,
}

fn core(name: &str) -> Option<Output> {
    match name {
        "print" => Some(Output::Print),
        "println" => Some(Output::Println),
        _ => None,
    }
}

struct Binding {
    ty: Type,
    id: usize,
    declaration: Span,
}

struct Analyzer<'a> {
    syms: &'a SymbolInterner,
    scopes: Vec<HashMap<Symbol, Binding>>,
    next_id: usize,
    loop_depth: usize,
}

pub(crate) fn analyze_package(ci: &CompilerInstance, file: &SourceFile) -> Option<Vec<Statement>> {
    let mut analyzer = Analyzer {
        syms: &ci.syms,
        scopes: Vec::new(),
        next_id: 0,
        loop_depth: 0,
    };
    match parse_file(file, &ci.syms).and_then(|file| analyzer.block(&file.exprs)) {
        Ok(program) => Some(program),
        Err(error) => {
            ci.dctx.accumulate(error);
            None
        }
    }
}

impl Analyzer<'_> {
    fn lookup(&self, name: Symbol, span: Span) -> Result<&Binding, Diag> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name))
            .ok_or_else(|| {
                let text = self.syms.spelling(name);
                if core(&text).is_some() {
                    Diag::error(span, "expected an integer, found a function")
                } else {
                    Diag::error(span, format!("unknown name `{text}`"))
                }
            })
    }

    fn integer(&self, expr: &Expr) -> Result<Integer, Diag> {
        match self.value(expr)? {
            Value::Int(n) => Ok(n),
            Value::Bool(_) => Err(Diag::error(
                expr.span,
                "expected an integer, found a boolean",
            )),
            Value::Scalar(_) => Err(Diag::error(
                expr.span,
                "expected an integer, found `str | unit`",
            )),
            Value::Str(_) => Err(Diag::error(
                expr.span,
                "expected an integer, found a string",
            )),
        }
    }

    fn boolean(&self, expr: &Expr) -> Result<Boolean, Diag> {
        match self.value(expr)? {
            Value::Bool(test) => Ok(test),
            _ => Err(Diag::error(expr.span, "expected a boolean condition")),
        }
    }

    fn value(&self, expr: &Expr) -> Result<Value, Diag> {
        match &expr.kind {
            ExprKind::LitConst(data) if matches!(data.kind, LitConstKind::Str { .. }) => {
                Ok(Value::Str(StrValue::Literal(self.syms.spelling(data.sym))))
            }
            ExprKind::LitConst(data) => self
                .syms
                .spelling(data.sym)
                .parse()
                .map(Integer::Literal)
                .map(Value::Int)
                .map_err(|_| {
                    Diag::error(
                        expr.span,
                        "integer literal exceeds the stage0 signed 64-bit limit",
                    )
                }),
            ExprKind::Ref(name) => {
                let binding = self.lookup(*name, expr.span)?;
                Ok(match binding.ty {
                    Type::Scalar => Value::Scalar(Scalar::Local(binding.id)),
                    Type::Bool => Value::Bool(Boolean::Local(binding.id)),
                    Type::Int => Value::Int(Integer::Local(binding.id)),
                    Type::Str => Value::Str(StrValue::Local(binding.id)),
                })
            }
            ExprKind::Paren { inner } => self.value(inner),
            ExprKind::MethodCall {
                receiver,
                name,
                args,
            } => {
                let method = self.syms.spelling(name.value);
                let string = || {
                    let Value::Str(text) = self.value(receiver)? else {
                        return Err(Diag::error(
                            receiver.span,
                            format!("`{method}` requires a string"),
                        ));
                    };
                    Ok(text)
                };
                match (method.as_str(), args.as_slice()) {
                    ("byteLen", []) => Ok(Value::Int(Integer::ByteLen(string()?))),
                    ("isAsciiDigit", []) => Ok(Value::Bool(Boolean::AsciiDigit(string()?))),
                    ("byteLen" | "isAsciiDigit", [first, ..]) => Err(Diag::error(
                        first.span,
                        "expected a method call with no arguments",
                    )),
                    ("scalarAt", [pos]) => {
                        Ok(Value::Scalar(Scalar::At(string()?, self.integer(pos)?)))
                    }
                    ("scalarAt", _) => {
                        Err(Diag::error(expr.span, "`scalarAt` expects one byte offset"))
                    }
                    _ => Err(Diag::error(name.span, format!("unknown method `{method}`"))),
                }
            }
            ExprKind::Infix { lhs, op, rhs } if matches!(op.value, InfixOp::Lt) => Ok(Value::Bool(
                Boolean::Less(self.integer(lhs)?, self.integer(rhs)?),
            )),
            ExprKind::Infix { lhs, op, rhs } if matches!(op.value, InfixOp::Add) => Ok(Value::Int(
                Integer::Add(Box::new(self.integer(lhs)?), Box::new(self.integer(rhs)?)),
            )),
            _ => Err(Diag::error(expr.span, "expected an integer expression")),
        }
    }

    fn block(&mut self, exprs: &[Expr]) -> Result<Vec<Statement>, Diag> {
        self.scopes.push(HashMap::new());
        let result = exprs.iter().map(|expr| self.statement(expr)).collect();
        self.scopes.pop();
        result
    }

    fn declare(&mut self, name: Symbol, span: Span, ty: Type) -> Result<usize, Diag> {
        let text = self.syms.spelling(name);
        if core(&text).is_some() {
            return Err(Diag::error(
                span,
                format!("cannot shadow `std.core.{text}`"),
            ));
        }
        let scope = self
            .scopes
            .last_mut()
            .expect("statements belong to a block");
        if let Some(previous) = scope.get(&name) {
            return Err(Diag::error(span, "duplicate binding in this scope")
                .label(previous.declaration, "first declared here"));
        }
        let id = self.next_id;
        self.next_id += 1;
        scope.insert(
            name,
            Binding {
                id,
                ty,
                declaration: span,
            },
        );
        Ok(id)
    }

    fn loop_body(&mut self, body: &Body) -> Result<Vec<Statement>, Diag> {
        self.loop_depth += 1;
        let result = self.block(&body.exprs);
        self.loop_depth -= 1;
        result
    }

    fn scalar_arm<T>(
        &mut self,
        arm: &MatchArm,
        guard: impl FnOnce(&Self) -> Result<T, Diag>,
    ) -> Result<(T, ScalarArm), Diag> {
        self.scopes.push(HashMap::new());
        let pat = &arm.pat;
        let binding = match pat.value {
            Pattern::Ident(name) => Some(self.declare(name, pat.span, Type::Str)?),
            Pattern::Wildcard => None,
            _ => {
                return Err(Diag::error(
                    pat.span,
                    "expected a name or `_` after the unit arm",
                ));
            }
        };
        let test = guard(self)?;
        let body = self.block(&arm.body.value.exprs)?;
        self.scopes.pop();
        Ok((test, ScalarArm { binding, body }))
    }

    fn statement(&mut self, expr: &Expr) -> Result<Statement, Diag> {
        match &expr.kind {
            ExprKind::Bind { pat, init } => {
                let name = match pat.value {
                    Pattern::Wildcard => return Ok(Statement::Discard(self.value(init)?)),
                    Pattern::Ident(name) => name,
                    Pattern::Unit | Pattern::LitConst { .. } => {
                        return Err(Diag::error(pat.span, "stage0 requires a name or wildcard"));
                    }
                };
                // A shadowing initializer still sees the outer binding.
                let value = self.value(init)?;
                let id = self.declare(name, pat.span, value.ty())?;
                Ok(Statement::Bind(id, value))
            }
            ExprKind::Assign { name, op, rhs } => {
                let binding = self.lookup(name.value, name.span)?;
                let id = binding.id;
                let value = match op {
                    AssignOp::Set => {
                        let value = self.value(rhs)?;
                        if value.ty() != binding.ty {
                            return Err(Diag::error(
                                rhs.span,
                                "assignment changes the type of the binding",
                            )
                            .label(binding.declaration, "declared here"));
                        }
                        value
                    }
                    AssignOp::Add => {
                        if binding.ty != Type::Int {
                            return Err(Diag::error(name.span, "`+=` requires an integer binding"));
                        }
                        Value::Int(Integer::Add(
                            Box::new(Integer::Local(id)),
                            Box::new(self.integer(rhs)?),
                        ))
                    }
                };
                Ok(Statement::Assign(id, value))
            }
            ExprKind::Call { callee, args } => {
                let ExprKind::Ref(name) = callee.kind else {
                    return Err(Diag::error(callee.span, "expected a function name"));
                };
                let text = self.syms.spelling(name);
                let output = core(&text).ok_or_else(|| {
                    Diag::error(callee.span, format!("unknown function `{text}`"))
                })?;
                let [arg] = args.as_slice() else {
                    return Err(Diag::error(expr.span, "expected one argument"));
                };
                Ok(Statement::Print(output, self.integer(arg)?))
            }
            ExprKind::Loop { body } => Ok(Statement::Loop(self.loop_body(&body.value)?)),
            ExprKind::Break { expr: None } if self.loop_depth > 0 => Ok(Statement::Break),
            ExprKind::Break { expr: None } => Err(Diag::error(expr.span, "`break` outside a loop")),
            ExprKind::Match { scrutinee, arms } => {
                let Value::Scalar(scalar) = self.value(scrutinee)? else {
                    return Err(Diag::error(
                        scrutinee.span,
                        "stage0 expects `str | unit` in a match",
                    ));
                };
                let [unit, guarded @ .., fallback] = arms.as_slice() else {
                    return Err(Diag::error(
                        expr.span,
                        "stage0 requires a unit arm and a scalar fallback",
                    ));
                };
                if !matches!(unit.value.pat.value, Pattern::Unit) || unit.value.guard.is_some() {
                    return Err(Diag::error(
                        unit.value.pat.span,
                        "stage0 expects an unguarded `()` in the first arm",
                    ));
                }
                let eof = self.block(&unit.value.body.value.exprs)?;
                let mut branches = Vec::new();
                for arm in guarded {
                    let Some(test) = &arm.value.guard else {
                        return Err(Diag::error(
                            arm.span,
                            "only the final scalar arm may omit its guard",
                        ));
                    };
                    let (test, body) = self.scalar_arm(&arm.value, |this| this.boolean(test))?;
                    branches.push((test, body));
                }
                if let Some(test) = &fallback.value.guard {
                    return Err(Diag::error(
                        test.span,
                        "the final scalar arm must be unguarded",
                    ));
                }
                let (_, fallback) = self.scalar_arm(&fallback.value, |_| Ok(()))?;
                Ok(Statement::MatchScalar {
                    scalar,
                    eof,
                    guarded: branches,
                    fallback,
                })
            }
            ExprKind::While { cond, body } => Ok(Statement::While(
                self.boolean(cond)?,
                self.loop_body(&body.value)?,
            )),
            _ => Err(Diag::error(expr.span, "unsupported stage0 statement")),
        }
    }
}
