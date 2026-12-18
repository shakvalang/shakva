use crate::{
    ci::CompilerInstance,
    diag::Diag,
    source_file::{SourceFile, Span},
    symbol::{Symbol, SymbolInterner},
    syntax::*,
};
use std::collections::HashMap;

pub(crate) enum Statement {
    Bind(usize, Integer),
    Assign(usize, Integer),
    Print(Output, Integer),
    While(Integer, Integer, Vec<Statement>),
}

pub(crate) enum Integer {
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
    id: usize,
    mutability: Mutability,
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
        match &expr.kind {
            ExprKind::LitConst(data) => self
                .syms
                .spelling(data.sym)
                .parse()
                .map(Integer::Literal)
                .map_err(|_| {
                    Diag::error(
                        expr.span,
                        "integer literal exceeds the stage0 signed 64-bit limit",
                    )
                }),
            ExprKind::Ref(name) => Ok(Integer::Local(self.lookup(*name, expr.span)?.id)),
            ExprKind::Paren { inner } => self.integer(inner),
            ExprKind::Infix { lhs, op, rhs } if matches!(op.value, InfixOp::Add) => Ok(
                Integer::Add(Box::new(self.integer(lhs)?), Box::new(self.integer(rhs)?)),
            ),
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
            ExprKind::Bind {
                name,
                mutability,
                init,
            } => {
                let text = self.syms.spelling(name.value);
                if core(&text).is_some() {
                    return Err(Diag::error(
                        name.span,
                        format!("cannot shadow `std.core.{text}`"),
                    ));
                }
                // A shadowing initializer still sees the outer binding.
                let value = self.integer(init)?;
                let scope = self
                    .scopes
                    .last_mut()
                    .expect("statements belong to a block");
                if let Some(previous) = scope.get(&name.value) {
                    return Err(Diag::error(name.span, "duplicate binding in this scope")
                        .label(previous.declaration, "first declared here"));
                }
                let id = self.next_id;
                self.next_id += 1;
                scope.insert(
                    name.value,
                    Binding {
                        id,
                        mutability: *mutability,
                        declaration: name.span,
                    },
                );
                Ok(Statement::Bind(id, value))
            }
            ExprKind::Assign { name, op, rhs } => {
                let binding = self.lookup(name.value, name.span)?;
                if binding.mutability == Mutability::Immutable {
                    return Err(
                        Diag::error(name.span, "cannot assign to an immutable binding").label(
                            binding.declaration,
                            "declare with `mut` to allow reassignment",
                        ),
                    );
                }
                let value = self.integer(rhs)?;
                let id = binding.id;
                Ok(Statement::Assign(
                    id,
                    match op {
                        AssignOp::Set => value,
                        AssignOp::Add => {
                            Integer::Add(Box::new(Integer::Local(id)), Box::new(value))
                        }
                    },
                ))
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
