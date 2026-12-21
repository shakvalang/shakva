use crate::{
    diag::Diag,
    source_file::{SourceFile, Span, Spanned},
    symbol::SymbolInterner,
    syntax::*,
};
use TokenKind::*;

type Parsed<T> = Result<T, Diag>;
// Bound recursive descent and the depth of the resulting boxed tree.
const MAX_DEPTH: usize = 96;

pub(crate) fn parse_file(file: &SourceFile, syms: &SymbolInterner) -> Parsed<ShakvaFile> {
    let mut lexer = Lexer::new(&file.text, file.span.lo(), syms);
    let current = lexer.next_token();
    let mut parser = Parser { lexer, current };
    Ok(ShakvaFile {
        exprs: parser.sequence(Eof, 0)?,
    })
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    current: Token,
}

fn through(first: Span, last: Span) -> Span {
    Span::try_new(first.lo(), last.hi()).expect("tokens occur in source order")
}

impl Parser<'_> {
    fn bump(&mut self) -> Token {
        std::mem::replace(&mut self.current, self.lexer.next_token())
    }

    fn require(&mut self, kind: TokenKind, message: &str) -> Parsed<Token> {
        if self.current.kind != kind {
            return Err(Diag::error(self.current.span, message));
        }
        Ok(self.bump())
    }

    fn sequence(&mut self, end: TokenKind, depth: usize) -> Parsed<Vec<Expr>> {
        let mut exprs = Vec::new();
        while self.current.kind != end && self.current.kind != Eof {
            exprs.push(self.statement(depth)?);
            if self.current.kind == Semi {
                self.bump();
            } else if self.current.kind != end
                && self.current.kind != Eof
                && !self.current.line_break_before
            {
                return Err(Diag::error(self.current.span, "expected a newline or `;`"));
            }
        }
        Ok(exprs)
    }

    fn statement(&mut self, depth: usize) -> Parsed<Expr> {
        let start = self.current.span;
        if self.current.kind == WhileKw {
            self.bump();
            let cond = Box::new(self.expr(0, depth)?);
            let open = self.require(LBrace, "expected `{` after condition")?;
            let exprs = self.sequence(RBrace, depth + 1)?;
            let close = self.require(RBrace, "expected `}`")?;
            let body = Spanned {
                value: Body { exprs },
                span: through(open.span, close.span),
            };
            return Ok(Expr {
                kind: ExprKind::While { cond, body },
                span: through(start, close.span),
            });
        }
        if !matches!(self.current.kind, Ident | Wildcard) {
            return Err(Diag::error(
                start,
                "expected a binding, assignment, call or `while`",
            ));
        }
        let head = self.bump();
        if self.current.line_break_before {
            return Err(Diag::error(
                self.current.span,
                "unexpected newline after name",
            ));
        }
        let op = self.bump();
        if head.kind == Wildcard && op.kind != Bind {
            return Err(Diag::error(op.span, "expected `:=` after wildcard `_`"));
        }
        if op.kind == LParen {
            let arg = self.expr(0, depth)?;
            if self.current.kind == Comma {
                self.bump();
            }
            let close = self.require(RParen, "expected `)` after one argument")?;
            let callee = Box::new(Expr {
                kind: ExprKind::Ref(head.sym),
                span: head.span,
            });
            return Ok(Expr {
                kind: ExprKind::Call {
                    callee,
                    args: vec![arg],
                },
                span: through(start, close.span),
            });
        }
        if !matches!(op.kind, Bind | Rebind | PlusEq) {
            return Err(Diag::error(op.span, "expected `:=`, `=`, `+=` or `(`"));
        }
        let rhs = Box::new(self.expr(0, depth)?);
        let end = rhs.span;
        let kind = if op.kind == Bind {
            let pat = Spanned {
                value: if head.kind == Wildcard {
                    Pattern::Wildcard
                } else {
                    Pattern::Ident(head.sym)
                },
                span: head.span,
            };
            ExprKind::Bind { pat, init: rhs }
        } else {
            ExprKind::Assign {
                name: Spanned {
                    value: head.sym,
                    span: head.span,
                },
                op: if op.kind == Rebind {
                    AssignOp::Set
                } else {
                    AssignOp::Add
                },
                rhs,
            }
        };
        Ok(Expr {
            kind,
            span: through(start, end),
        })
    }

    fn expr(&mut self, min_bp: u8, mut depth: usize) -> Parsed<Expr> {
        if depth >= MAX_DEPTH {
            return Err(Diag::error(
                self.current.span,
                "stage0 nesting limit exceeded",
            ));
        }
        let token = self.bump();
        let mut span = token.span;
        let kind = match token.kind {
            Ident => ExprKind::Ref(token.sym),
            Wildcard => return Err(Diag::error(span, "wildcard `_` cannot be used as a value")),
            Literal(kind) => ExprKind::LitConst(LitConstData {
                kind,
                sym: token.sym,
            }),
            LParen => {
                let inner = Box::new(self.expr(0, depth + 1)?);
                span = through(span, self.require(RParen, "expected `)`")?.span);
                ExprKind::Paren { inner }
            }
            _ => {
                return Err(Diag::error(
                    span,
                    "expected an integer, name or parenthesized expression",
                ));
            }
        };
        let mut lhs = Expr { kind, span };
        while !self.current.line_break_before {
            let value = match self.current.kind {
                Plus => InfixOp::Add,
                Lt => InfixOp::Lt,
                _ => break,
            };
            let (left, right) = value.bp();
            if left < min_bp {
                break;
            }
            let op = Spanned {
                value,
                span: self.bump().span,
            };
            depth += 1;
            let rhs = self.expr(right, depth)?;
            let span = through(lhs.span, rhs.span);
            lhs = Expr {
                kind: ExprKind::Infix {
                    lhs: Box::new(lhs),
                    op,
                    rhs: Box::new(rhs),
                },
                span,
            };
        }
        Ok(lhs)
    }
}
