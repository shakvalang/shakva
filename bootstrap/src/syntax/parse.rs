use crate::{
    diag::Diag,
    source_file::{BytePos, SourceFile, Span, Spanned},
    symbol::SymbolInterner,
    syntax::*,
};
use TokenKind::*;

type Parsed<T> = Result<T, Diag>;
// Bound recursive descent and the number of suffixes at each level.
pub(crate) const MAX_DEPTH: usize = 96;

pub(crate) fn parse_file(file: &SourceFile, syms: &SymbolInterner) -> Parsed<ShakvaFile> {
    let mut lexer = Lexer::new(&file.text, file.span.lo(), syms);
    let current = lexer.next_token();
    let mut parser = Parser {
        lexer,
        current,
        syms,
    };
    parser.file()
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

    fn take(&mut self, kind: TokenKind) -> bool {
        if self.current.kind != kind {
            return false;
        }
        self.bump();
        true
    }

    fn type_name(&mut self) -> Parsed<TypeName> {
        let list = self.take(LBracket);
        let name = self.require(Ident, "expected a type name")?;
        if list {
            self.require(RBracket, "expected `]`")?;
        }
        Ok(TypeName { name, list })
    }

    fn record(&mut self) -> Parsed<Record> {
        let name = self.require(Ident, "expected a record name")?;
        self.require(Rebind, "expected `=`")?;
        self.require(LBrace, "expected a record type")?;
        let mut fields = Vec::new();
        while self.current.kind != RBrace {
            let field = self.require(Ident, "expected a field name")?;
            self.require(Colon, "expected `:`")?;
            fields.push((field, self.type_name()?));
            if !self.take(Comma) {
                break;
            }
        }
        self.require(RBrace, "expected `}`")?;
        Ok(Record { name, fields })
    }

    fn function(&mut self) -> Parsed<Function> {
        let name = self.require(Ident, "expected a function name")?;
        self.require(LParen, "expected `(`")?;
        let mut params = Vec::new();
        while self.current.kind != RParen {
            let inout = self.take(InoutKw);
            let name = self.require(Ident, "expected a parameter name")?;
            self.require(Colon, "stage0 requires a parameter type")?;
            params.push(Param {
                name,
                inout,
                ty: self.type_name()?,
            });
            if !self.take(Comma) {
                break;
            }
        }
        self.require(RParen, "expected `)`")?;
        self.require(Arrow, "stage0 requires a result type")?;
        Ok(Function {
            name,
            params,
            result: self.type_name()?,
            body: self.body(0)?,
        })
    }

    fn file(&mut self) -> Parsed<ShakvaFile> {
        let mut file = ShakvaFile {
            records: vec![],
            functions: vec![],
            constants: vec![],
            exprs: vec![],
        };
        while self.current.kind != Eof {
            let start = self.current.span;
            if self.take(TypeKw) {
                file.records.push(self.record()?);
            } else if self.take(ConstKw) {
                let name = self.require(Ident, "expected a constant name")?;
                self.require(Bind, "expected `:=`")?;
                self.require(LBracket, "stage0 requires a constant string list")?;
                let (items, _) = self.arguments(RBracket, 1)?;
                file.constants.push((name, items));
            } else {
                let public = self.take(PubKw);
                if self.take(FnKw) {
                    file.functions.push(self.function()?);
                } else if public {
                    return Err(Diag::error(start, "expected `fn` after `pub`"));
                } else {
                    file.exprs.push(self.statement(0)?);
                }
            }
            self.separator(Eof)?;
        }
        Ok(file)
    }

    fn separator(&mut self, end: TokenKind) -> Parsed<()> {
        if !self.take(Semi)
            && self.current.kind != end
            && self.current.kind != Eof
            && !self.current.line_break_before
        {
            return Err(Diag::error(self.current.span, "expected a newline or `;`"));
        }
        Ok(())
    }

    fn arguments(&mut self, end: TokenKind, depth: usize) -> Parsed<(Vec<Expr>, Span)> {
        let mut args = Vec::new();
        while self.current.kind != end {
            let start = self.current.span;
            let inout = end == RParen && self.take(InoutKw);
            let arg = self.expr(0, depth)?;
            args.push(if inout {
                Expr {
                    span: through(start, arg.span),
                    kind: ExprKind::InOut(Box::new(arg)),
                }
            } else {
                arg
            });
            if !self.take(Comma) {
                break;
            }
        }
        Ok((args, self.require(end, "expected closing delimiter")?.span))
    }

    fn sequence(&mut self, end: TokenKind, depth: usize) -> Parsed<Vec<Expr>> {
        let mut exprs = Vec::new();
        while self.current.kind != end && self.current.kind != Eof {
            exprs.push(self.statement(depth)?);
            self.separator(end)?;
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
        if self.take(ContinueKw) {
            return Ok(Expr {
                kind: ExprKind::Continue,
                span: start,
            });
        }
        if self.take(ReturnKw) {
            let expr = if self.current.line_break_before
                || matches!(self.current.kind, Semi | RBrace | Eof)
            {
                None
            } else {
                Some(Box::new(self.expr(0, depth + 1)?))
            };
            let span = expr.as_ref().map_or(start, |e| through(start, e.span));
            return Ok(Expr {
                kind: ExprKind::Return { expr },
                span,
            });
        }
        if self.take(IfKw) {
            let cond = Box::new(self.expr(0, depth + 1)?);
            let body = self.body(depth)?;
            let mut end = body.span;
            let if_branch = Spanned {
                span: through(start, end),
                value: IfBranch { cond, body },
            };
            let mut elif_branches = vec![];
            while self.take(ElifKw) {
                let cond = self.expr(0, depth + 1)?;
                let body = self.body(depth)?;
                end = body.span;
                elif_branches.push(Spanned {
                    span: through(cond.span, end),
                    value: ElifBranch { cond, body },
                });
            }
            let else_branch = if self.take(ElseKw) {
                let body = self.body(depth)?;
                end = body.span;
                Some(Spanned {
                    span: end,
                    value: ElseBranch { body },
                })
            } else {
                None
            };
            return Ok(Expr {
                kind: ExprKind::If {
                    if_branch,
                    elif_branches,
                    else_branch,
                },
                span: through(start, end),
            });
        }
        let lhs = if self.current.kind == Wildcard {
            self.bump();
            if self.current.kind != Bind {
                return Err(Diag::error(
                    self.current.span,
                    "expected `:=` after wildcard `_`",
                ));
            }
            None
        } else {
            Some(self.expr(0, depth)?)
        };
        if self.current.line_break_before
            && matches!(self.current.kind, Bind | Rebind | PlusEq | LParen)
        {
            return Err(Diag::error(
                self.current.span,
                "unexpected newline after name",
            ));
        }
        if !matches!(self.current.kind, Bind | Rebind | PlusEq) {
            return Ok(lhs.expect("a wildcard requires a binding"));
        }
        let op = self.bump();
        let rhs = Box::new(self.expr(0, depth + 1)?);
        let span = through(start, rhs.span);
        let kind = if op.kind == Bind {
            let value = match lhs {
                None => Pattern::Wildcard,
                Some(Expr {
                    kind: ExprKind::Ref(name),
                    ..
                }) => Pattern::Ident(name),
                _ => return Err(Diag::error(start, "expected a binding name")),
            };
            ExprKind::Bind {
                pat: Spanned { value, span: start },
                init: rhs,
            }
        } else {
            ExprKind::Assign {
                place: Box::new(lhs.expect("only bindings start with a wildcard")),
                op: if op.kind == Rebind {
                    AssignOp::Set
                } else {
                    AssignOp::Add
                },
                rhs,
            }
        };
        Ok(Expr { kind, span })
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
            TrueKw | FalseKw => ExprKind::Bool(token.kind == TrueKw),
            NotKw => ExprKind::Prefix {
                op: Spanned {
                    value: PrefixOp::Not,
                    span,
                },
                rhs: {
                    let rhs = self.expr(6, depth + 1)?;
                    span = through(span, rhs.span);
                    Box::new(rhs)
                },
            },
            LBracket => {
                let (args, end) = self.arguments(RBracket, depth + 1)?;
                span = through(span, end);
                ExprKind::List(args)
            }
            LBrace => {
                let mut fields = vec![];
                while self.current.kind != RBrace {
                    let field = self.require(Ident, "expected a field name")?;
                    let value = if self.take(Colon) {
                        self.expr(0, depth + 1)?
                    } else {
                        Expr {
                            kind: ExprKind::Ref(field.sym),
                            span: field.span,
                        }
                    };
                    fields.push((field, value));
                    if !self.take(Comma) {
                        break;
                    }
                }
                span = through(span, self.require(RBrace, "expected `}`")?.span);
                ExprKind::Record(fields)
            }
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
            if matches!(self.current.kind, Dot | LParen | LBracket) {
                depth += 1;
                if depth >= MAX_DEPTH {
                    return Err(Diag::error(
                        self.current.span,
                        "stage0 nesting limit exceeded",
                    ));
                }
                let start = lhs.span;
                let (kind, end) = if self.take(Dot) {
                    let field = self.require(Ident, "expected a field or method name")?;
                    if self.current.line_break_before && self.current.kind == LParen {
                        return Err(Diag::error(
                            self.current.span,
                            "unexpected newline after name",
                        ));
                    }
                    let mutable = !self.current.line_break_before && self.take(Excl);
                    if !self.current.line_break_before && self.take(LParen) {
                        let (args, end) = self.arguments(RParen, depth)?;
                        let receiver = if mutable {
                            Expr {
                                span: lhs.span,
                                kind: ExprKind::InOut(Box::new(lhs)),
                            }
                        } else {
                            lhs
                        };
                        (
                            ExprKind::MethodCall {
                                receiver: Box::new(receiver),
                                args,
                                name: Spanned {
                                    value: field.sym,
                                    span: field.span,
                                },
                            },
                            end,
                        )
                    } else {
                        if mutable {
                            return Err(Diag::error(
                                self.current.span,
                                "expected method arguments",
                            ));
                        }
                        (ExprKind::Field(Box::new(lhs), field), field.span)
                    }
                } else if self.take(LBracket) {
                    let index = self.expr(0, depth)?;
                    let end = self.require(RBracket, "expected `]`")?.span;
                    (ExprKind::Index(Box::new(lhs), Box::new(index)), end)
                } else {
                    self.bump();
                    let (args, end) = self.arguments(RParen, depth)?;
                    (
                        ExprKind::Call {
                            callee: Box::new(lhs),
                            args,
                        },
                        end,
                    )
                };
                lhs = Expr {
                    span: through(start, end),
                    kind,
                };
                continue;
            }
            let value = match self.current.kind {
                Plus => InfixOp::Add,
                Minus => InfixOp::Sub,
                Eq => InfixOp::Eq,
                Ne => InfixOp::Ne,
                AndKw => InfixOp::And,
                OrKw => InfixOp::Or,
                Lt => InfixOp::Lt,
                _ => break,
            };
            let (left, right) = value.bp();
            if left < min_bp {
                break;
            }
            let op_span = self.bump().span;
            depth += 1;
            let rhs = self.expr(right, depth)?;
            let span = through(lhs.span, rhs.span);
            let comparison = match value {
                InfixOp::Eq => Some(CompareOp::Eq),
                InfixOp::Ne => Some(CompareOp::Ne),
                InfixOp::Lt => Some(CompareOp::Lt),
                _ => None,
            };
            if let Some(value) = comparison {
                let op = Spanned {
                    value,
                    span: op_span,
                };
                // Parentheses keep (a == b) == c distinct from a == b == c.
                if let ExprKind::Compare { rest, .. } = &mut lhs.kind {
                    rest.push((op, rhs));
                    lhs.span = span;
                } else {
                    lhs = Expr {
                        span,
                        kind: ExprKind::Compare {
                            first: Box::new(lhs),
                            rest: vec![(op, rhs)],
                        },
                    };
                }
                continue;
            }
            lhs = Expr {
                kind: ExprKind::Infix {
                    lhs: Box::new(lhs),
                    op: Spanned {
                        value,
                        span: op_span,
                    },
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
