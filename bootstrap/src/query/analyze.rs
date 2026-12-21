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
    While(Integer, Integer, Vec<Statement>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Type {
    Int,
    Str,
}

pub(crate) enum Value {
    Int(Integer),
    Str(StrValue),
}

impl Value {
    fn ty(&self) -> Type {
        match self {
            Self::Int(_) => Type::Int,
            Self::Str(_) => Type::Str,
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
}

pub(crate) fn analyze_package(ci: &CompilerInstance, file: &SourceFile) -> Option<Vec<Statement>> {
    let mut analyzer = Analyzer {
        syms: &ci.syms,
        scopes: Vec::new(),
        next_id: 0,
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
            Value::Str(_) => Err(Diag::error(
                expr.span,
                "expected an integer, found a string",
            )),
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
                    Type::Int => Value::Int(Integer::Local(binding.id)),
                    Type::Str => Value::Str(StrValue::Local(binding.id)),
                })
            }
            ExprKind::Paren { inner } => self.value(inner),
            ExprKind::MethodCall { receiver, name } => {
                let method = self.syms.spelling(name.value);
                if method != "byteLen" {
                    return Err(Diag::error(name.span, format!("unknown method `{method}`")));
                }
                let Value::Str(text) = self.value(receiver)? else {
                    return Err(Diag::error(receiver.span, "`byteLen` requires a string"));
                };
                Ok(Value::Int(Integer::ByteLen(text)))
            }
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

    fn statement(&mut self, expr: &Expr) -> Result<Statement, Diag> {
        match &expr.kind {
            ExprKind::Bind { pat, init } => {
                let name = match pat.value {
                    Pattern::Wildcard => return Ok(Statement::Discard(self.value(init)?)),
                    Pattern::Ident(name) => name,
                    Pattern::LitConst { .. } => {
                        return Err(Diag::error(pat.span, "stage0 requires a name or wildcard"));
                    }
                };
                let text = self.syms.spelling(name);
                if core(&text).is_some() {
                    return Err(Diag::error(
                        pat.span,
                        format!("cannot shadow `std.core.{text}`"),
                    ));
                }
                // A shadowing initializer still sees the outer binding.
                let value = self.value(init)?;
                let scope = self
                    .scopes
                    .last_mut()
                    .expect("statements belong to a block");
                if let Some(previous) = scope.get(&name) {
                    return Err(Diag::error(pat.span, "duplicate binding in this scope")
                        .label(previous.declaration, "first declared here"));
                }
                let id = self.next_id;
                self.next_id += 1;
                scope.insert(
                    name,
                    Binding {
                        id,
                        ty: value.ty(),
                        declaration: pat.span,
                    },
                );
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
            ExprKind::While { cond, body } => {
                let mut test = cond.as_ref();
                while let ExprKind::Paren { inner } = &test.kind {
                    test = inner;
                }
                if let ExprKind::Infix { lhs, op, rhs } = &test.kind
                    && matches!(op.value, InfixOp::Lt)
                {
                    return Ok(Statement::While(
                        self.integer(lhs)?,
                        self.integer(rhs)?,
                        self.block(&body.value.exprs)?,
                    ));
                }
                Err(Diag::error(
                    test.span,
                    "stage0 expects a `<` comparison in a while condition",
                ))
            }
            _ => Err(Diag::error(expr.span, "unsupported stage0 statement")),
        }
    }
}
