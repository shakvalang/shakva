use crate::{
    diag::Diag,
    source_file::{BytePos, SourceFile, Span, Spanned},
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
    let mut parser = Parser {
        lexer,
        current,
        syms,
    };
    Ok(ShakvaFile {
        exprs: parser.sequence(Eof, 0)?,
    })
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    current: Token,
    syms: &'a SymbolInterner,
}

fn through(first: Span, last: Span) -> Span {
    Span::try_new(first.lo(), last.hi()).expect("tokens occur in source order")
}

fn decode_string(raw: &str, start: BytePos) -> Parsed<String> {
    let mut decoded = String::new();
    let mut chars = raw[1..raw.len() - 1].char_indices();
    while let Some((offset, c)) = chars.next() {
        if c != '\\' {
            decoded.push(c);
            continue;
        }
        let (_, escape) = chars
            .next()
            .expect("a trailing backslash would escape the closing quote");
        decoded.push(match escape {
            '\'' | '\\' => escape,
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            _ => {
                // Offsets into the body exclude the opening quote.
                let lo = start + BytePos::from(1 + offset as u32);
                let hi = lo + BytePos::from(1 + escape.len_utf8() as u32);
                let span = Span::try_new(lo, hi).expect("an escape spans at least two bytes");
                return Err(Diag::error(span, "unknown escape sequence"));
            }
        });
    }
    Ok(decoded)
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

    fn body(&mut self, depth: usize) -> Parsed<Spanned<Body>> {
        let open = self.require(LBrace, "expected `{`")?;
        let exprs = self.sequence(RBrace, depth + 1)?;
        let close = self.require(RBrace, "expected `}`")?;
        Ok(Spanned {
            value: Body { exprs },
            span: through(open.span, close.span),
        })
    }

    fn match_arm(&mut self, depth: usize) -> Parsed<Spanned<MatchArm>> {
        let token = self.bump();
        let mut span = token.span;
        let value = match token.kind {
            LParen => {
                span = through(
                    span,
                    self.require(RParen, "expected `)` in unit pattern")?.span,
                );
                Pattern::Unit
            }
            Ident => Pattern::Ident(token.sym),
            Wildcard => Pattern::Wildcard,
            _ => return Err(Diag::error(span, "expected `()`, a name or `_`")),
        };
        let pat = Spanned { value, span };
        let guard = if self.current.kind == IfKw {
            self.bump();
            Some(self.expr(0, depth)?)
        } else {
            None
        };
        self.require(FArrow, "expected `=>` after pattern")?;
        let body = if self.current.kind == LBrace {
            self.body(depth)?
        } else {
            let expr = self.statement(depth + 1)?;
            Spanned {
                span: expr.span,
                value: Body { exprs: vec![expr] },
            }
        };
        Ok(Spanned {
            span: through(span, body.span),
            value: MatchArm { pat, guard, body },
        })
    }

    fn statement(&mut self, depth: usize) -> Parsed<Expr> {
        let start = self.current.span;
        if depth >= MAX_DEPTH {
            return Err(Diag::error(start, "stage0 nesting limit exceeded"));
        }
        if self.current.kind == BreakKw {
            self.bump();
            return Ok(Expr {
                kind: ExprKind::Break { expr: None },
                span: start,
            });
        }
        if matches!(self.current.kind, WhileKw | LoopKw) {
            let keyword = self.bump();
            let cond = if keyword.kind == WhileKw {
                Some(Box::new(self.expr(0, depth)?))
            } else {
                None
            };
            let body = self.body(depth)?;
            let span = through(start, body.span);
            let kind = match cond {
                Some(cond) => ExprKind::While { cond, body },
                None => ExprKind::Loop { body },
            };
            return Ok(Expr { kind, span });
        }
        if self.current.kind == MatchKw {
            self.bump();
            let scrutinee = Box::new(self.expr(0, depth)?);
            self.require(LBrace, "expected `{` after match value")?;
            let mut arms = Vec::new();
            while !matches!(self.current.kind, RBrace | Eof) {
                arms.push(self.match_arm(depth + 1)?);
                if self.current.kind == Semi {
                    self.bump();
                } else if self.current.kind != RBrace && !self.current.line_break_before {
                    return Err(Diag::error(self.current.span, "expected a newline or `;`"));
                }
            }
            let close = self.require(RBrace, "expected `}`")?;
            return Ok(Expr {
                kind: ExprKind::Match { scrutinee, arms },
                span: through(start, close.span),
            });
        }
        if !matches!(self.current.kind, Ident | Wildcard) {
            return Err(Diag::error(
                start,
                "expected a binding, assignment, call, `while`, `loop`, `break` or `match`",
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
                sym: match kind {
                    LitConstKind::Str { terminated: false } => {
                        return Err(Diag::error(span, "unterminated string literal"));
                    }
                    LitConstKind::Str { terminated: true } => {
                        let decoded = decode_string(&self.syms.spelling(token.sym), span.lo())?;
                        self.syms.intern(&decoded)
                    }
                    _ => token.sym,
                },
            }),
            LParen => {
                let inner = Box::new(self.expr(0, depth + 1)?);
                span = through(span, self.require(RParen, "expected `)`")?.span);
                ExprKind::Paren { inner }
            }
            _ => {
                return Err(Diag::error(
                    span,
                    "expected an integer, string, name or parenthesized expression",
                ));
            }
        };
        let mut lhs = Expr { kind, span };
        while !self.current.line_break_before {
            if self.current.kind == Dot {
                self.bump();
                depth += 1;
                if depth >= MAX_DEPTH {
                    return Err(Diag::error(
                        self.current.span,
                        "stage0 nesting limit exceeded",
                    ));
                }
                let name = self.require(Ident, "expected a method name")?;
                if self.current.line_break_before {
                    return Err(Diag::error(
                        self.current.span,
                        "unexpected newline after name",
                    ));
                }
                self.require(LParen, "expected `(` after method name")?;
                let mut args = Vec::new();
                while self.current.kind != RParen {
                    args.push(self.expr(0, depth)?);
                    if self.current.kind != Comma {
                        break;
                    }
                    self.bump();
                }
                let close = self.require(RParen, "expected `)` after method arguments")?;
                lhs = Expr {
                    span: through(lhs.span, close.span),
                    kind: ExprKind::MethodCall {
                        receiver: Box::new(lhs),
                        args,
                        name: Spanned {
                            value: name.sym,
                            span: name.span,
                        },
                    },
                };
                continue;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_string_escapes() {
        // arrange
        let raw = r#"'я\'\\\n\r\t\0"'"#;

        // act
        let decoded = decode_string(raw, BytePos::from(7)).unwrap();

        // assert
        assert_eq!(decoded, "я'\\\n\r\t\0\"");
    }
}
