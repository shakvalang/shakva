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
        imports: vec![],
    };
    let mut result = parser.file(Eof, 0)?;
    result.imports = parser.imports;
    Ok(result)
}

struct Parser<'a> {
    imports: Vec<Token>,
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

    fn peek(&self) -> TokenKind {
        self.lexer.clone().next_token().kind
    }

    fn key(&self, pos: &mut usize) -> Token {
        let sym = self.syms.intern(&pos.to_string());
        *pos += 1;
        Token {
            sym,
            ..self.current
        }
    }

    fn bound(&self, depth: usize) -> Parsed<()> {
        if depth >= MAX_DEPTH {
            return Err(Diag::error(
                self.current.span,
                "stage0 nesting limit exceeded",
            ));
        }
        Ok(())
    }

    fn type_name(&mut self, depth: usize) -> Parsed<TypeName> {
        let first = self.type_atom(depth)?;
        if self.current.kind != Pipe {
            return Ok(first);
        }
        let mut variants = vec![first];
        while self.take(Pipe) {
            variants.push(self.type_atom(depth)?)
        }
        Ok(TypeName::Union(variants))
    }

    fn type_atom(&mut self, depth: usize) -> Parsed<TypeName> {
        self.bound(depth)?;
        if self.take(LBracket) {
            let item = self.type_name(depth + 1)?;
            self.require(RBracket, "expected `]`")?;
            return Ok(TypeName::List(Box::new(item)));
        }
        if self.take(LParen) {
            return self.tuple_type(depth + 1, false);
        }
        let name = self.require(Ident, "expected a type name")?;
        let mut path = vec![];
        while self.take(Dot) {
            path.push(self.require(Ident, "expected a type name")?);
        }
        Ok(TypeName::Name(name, path))
    }

    fn tuple_type(&mut self, depth: usize, signature: bool) -> Parsed<TypeName> {
        self.bound(depth)?;
        let mut fields = vec![];
        let mut modes = vec![];
        let mut pos = 0;
        let mut comma = false;
        let mut open = false;
        while self.current.kind != RParen {
            if self.take(Ellipsis) {
                open = true;
                break;
            }
            let mode = self.take(InoutKw);
            modes.push(mode);
            let k = self.current.kind;
            if matches!(k, FnKw | TypeKw | ConstKw) {
                self.bump();
                let key = self.require(Ident, "expected a name")?;
                let member = if k == FnKw {
                    self.require(LParen, "expected `(`")?;
                    Member::Function(self.tuple_type(depth + 1, true)?)
                } else {
                    self.require(Bind, "expected `:=`")?;
                    if k == TypeKw {
                        Member::Alias(self.type_name(depth + 1)?)
                    } else {
                        Member::Constant(self.expr(0, depth + 1)?)
                    }
                };
                fields.push((key, member));
            } else {
                let key = if k == Ident && self.peek() == Colon {
                    let t = self.bump();
                    self.bump();
                    t
                } else {
                    self.key(&mut pos)
                };
                fields.push((key, Member::Field(self.type_name(depth + 1)?)));
            }
            if !self.take(Comma) {
                break;
            }
            comma = true;
        }
        let end = self.require(RParen, "expected `)`")?;
        if self.take(Arrow) {
            if open || pos != fields.len() {
                return Err(Diag::error(end.span, "expected positional parameter types"));
            }
            let params = modes
                .into_iter()
                .zip(fields)
                .map(|(mode, (_, m))| {
                    let Member::Field(ty) = m else { unreachable!() };
                    (mode, ty)
                })
                .collect();
            return Ok(TypeName::Function(
                params,
                Box::new(self.type_name(depth + 1)?),
            ));
        }
        if signature || modes.contains(&true) {
            return Err(Diag::error(end.span, "expected a function type"));
        }
        if pos == 1
            && fields.len() == 1
            && !comma
            && !open
            && let Some((_, Member::Field(t))) = fields.pop()
        {
            return Ok(t);
        }
        Ok(TypeName::Tuple(fields, open))
    }

    fn parameters(&mut self, end: TokenKind, depth: usize) -> Parsed<Vec<Param>> {
        let mut params = vec![];
        while self.current.kind != end {
            let inout = self.take(InoutKw);
            let pattern = self.pattern(depth + 1)?;
            if inout && !matches!(pattern.value, Pattern::Ident(_)) {
                return Err(Diag::error(pattern.span, "expected a name after inout"));
            }
            let ty = if self.take(Colon) {
                Some(self.type_name(depth)?)
            } else {
                None
            };
            params.push(Param { pattern, inout, ty });
            if !self.take(Comma) {
                break;
            }
        }
        self.require(end, "expected end of parameter list")?;
        Ok(params)
    }

    fn file(&mut self, end: TokenKind, depth: usize) -> Parsed<ShakvaFile> {
        self.bound(depth)?;
        let mut file = ShakvaFile::default();
        while self.current.kind != end && self.current.kind != Eof {
            let start = self.current.span;
            let public = self.take(PubKw);
            let name = self.current;
            if matches!(name.kind, TypeKw | ConstKw | FnKw) {
                self.bump();
                let id = self.require(Ident, "expected a declaration name")?;
                if public {
                    file.public.push(id)
                }
                if name.kind == FnKw {
                    self.require(LParen, "expected `(`")?;
                    let params = self.parameters(RParen, depth + 1)?;
                    let result = if self.take(Arrow) {
                        Some(self.type_name(depth + 1)?)
                    } else {
                        None
                    };
                    file.functions.push(Function {
                        name: id,
                        params,
                        result,
                        body: self.body(depth + 1)?,
                    });
                } else {
                    self.require(Bind, "expected `:=`")?;
                    if name.kind == ConstKw {
                        file.constants.push((id, self.expr(0, depth + 1)?))
                    } else {
                        file.aliases.push((id, self.type_name(depth + 1)?))
                    }
                }
            } else {
                if public && !matches!(name.kind, Ident | LParen) {
                    return Err(Diag::error(
                        start,
                        "expected a declaration or binding after `pub`",
                    ));
                }
                let e = self.statement(depth)?;
                if public {
                    let ExprKind::Bind { pat, .. } = &e.kind else {
                        return Err(Diag::error(start, "expected a public binding"));
                    };
                    let len = file.public.len();
                    pat.value.names(pat.span, &mut file.public);
                    if len == file.public.len() {
                        return Err(Diag::error(start, "expected a named public binding"));
                    }
                }
                file.exprs.push(e)
            }
            self.separator(end)?;
        }
        Ok(file)
    }

    fn pattern(&mut self, depth: usize) -> Parsed<Spanned<Pattern>> {
        self.bound(depth)?;
        let token = self.bump();
        let mut span = token.span;
        let value = match token.kind {
            Ident => Pattern::Ident(token.sym),
            Wildcard => Pattern::Wildcard,
            LParen => {
                let mut fields = vec![];
                let mut pos = 0;
                let mut comma = false;
                let mut open = false;
                while self.current.kind != RParen {
                    if self.take(Ellipsis) {
                        open = true;
                        break;
                    }
                    let named = self.current.kind == Ident && self.peek() == Colon;
                    let key = if named {
                        let key = self.bump();
                        self.bump();
                        key
                    } else {
                        self.key(&mut pos)
                    };
                    let pat = if named && matches!(self.current.kind, RParen | Comma) {
                        Spanned {
                            span: key.span,
                            value: Pattern::Ident(key.sym),
                        }
                    } else {
                        self.pattern(depth + 1)?
                    };
                    fields.push((key, pat));
                    if !self.take(Comma) {
                        break;
                    }
                    comma = true;
                }
                span = through(span, self.require(RParen, "expected `)`")?.span);
                if !comma && pos == 1 && fields.len() == 1 && !open {
                    return Ok(fields.remove(0).1);
                }
                if !open && fields.is_empty() {
                    Pattern::Unit
                } else {
                    Pattern::Tuple(fields, open)
                }
            }
            _ => return Err(Diag::error(span, "expected a pattern")),
        };
        Ok(Spanned { value, span })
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
            let spread = end == RParen && self.take(Ellipsis);
            let inout = !spread && end == RParen && self.take(InoutKw);
            let arg = self.expr(0, depth)?;
            args.push(if spread {
                Expr {
                    span: through(start, arg.span),
                    kind: ExprKind::Spread(Box::new(arg)),
                }
            } else if inout {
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
        let pat = self.pattern(depth)?;
        let span = pat.span;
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

    fn conditional(&mut self, start: Span, depth: usize) -> Parsed<Expr> {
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
        Ok(Expr {
            kind: ExprKind::If {
                if_branch,
                elif_branches,
                else_branch,
            },
            span: through(start, end),
        })
    }
    fn tuple_binding_ahead(&mut self, depth: usize) -> bool {
        let saved = (self.current, self.lexer.clone());
        let result = self.pattern(depth + 1).is_ok() && self.current.kind == Bind;
        (self.current, self.lexer) = saved;
        result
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
        if self.current.kind == LParen {
            let saved = (self.current, self.lexer.clone());
            if let Ok(pat) = self.pattern(depth + 1)
                && !self.current.line_break_before
                && self.take(Bind)
            {
                let init = Box::new(self.expr(0, depth + 1)?);
                return Ok(Expr {
                    span: through(start, init.span),
                    kind: ExprKind::Bind { pat, init },
                });
            }
            (self.current, self.lexer) = saved;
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
            && (matches!(self.current.kind, Bind | Rebind | PlusEq)
                || (self.current.kind == LParen
                    && matches!(lhs.as_ref().map(|e| &e.kind), Some(ExprKind::Ref(_)))
                    && !self.tuple_binding_ahead(depth)))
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
            ImportKw => {
                let path = self.bump();
                if !matches!(path.kind, Literal(LitConstKind::Str { terminated: true })) {
                    return Err(Diag::error(path.span, "expected a static import path"));
                }
                let text = decode_string(&self.syms.spelling(path.sym), path.span.lo())?;
                span = through(span, path.span);
                self.imports.push(Token {
                    sym: self.syms.intern(&text),
                    span,
                    ..path
                });
                ExprKind::Import
            }
            ModKw => {
                self.require(LBrace, "expected `{`")?;
                let file = self.file(RBrace, depth + 1)?;
                span = through(span, self.require(RBrace, "expected `}`")?.span);
                ExprKind::Module(Box::new(file))
            }
            IfKw => {
                let expr = self.conditional(span, depth + 1)?;
                span = expr.span;
                expr.kind
            }
            LBrace => {
                let params = self.parameters(FArrow, depth + 1)?;
                let exprs = self.sequence(RBrace, depth + 1)?;
                span = through(span, self.require(RBrace, "expected `}`")?.span);
                ExprKind::Lambda(Box::new(Function {
                    name: token,
                    params,
                    result: None,
                    body: Spanned {
                        span,
                        value: Body { exprs },
                    },
                }))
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
                let mut pos = 0;
                let mut comma = false;
                let mut fields = vec![];
                while self.current.kind != RParen {
                    let named = self.current.kind == Ident && self.peek() == Colon;
                    let key = if named {
                        let k = self.bump();
                        self.bump();
                        k
                    } else {
                        self.key(&mut pos)
                    };
                    let val = if named && matches!(self.current.kind, RParen | Comma) {
                        Expr {
                            kind: ExprKind::Ref(key.sym),
                            span: key.span,
                        }
                    } else {
                        self.expr(0, depth + 1)?
                    };
                    fields.push((key, val));
                    if !self.take(Comma) {
                        break;
                    }
                    comma = true;
                }
                span = through(span, self.require(RParen, "expected `)`")?.span);
                if pos == 1 && fields.len() == 1 && !comma {
                    ExprKind::Paren {
                        inner: Box::new(fields.remove(0).1),
                    }
                } else {
                    ExprKind::Tuple(fields)
                }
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
                    let field = if matches!(self.current.kind, Literal(LitConstKind::Int { .. })) {
                        self.bump()
                    } else {
                        self.require(Ident, "expected a field or method name")?
                    };
                    if self.current.line_break_before
                        && self.current.kind == LParen
                        && !self.tuple_binding_ahead(depth)
                    {
                        return Err(Diag::error(
                            self.current.span,
                            "unexpected newline after name",
                        ));
                    }
                    let mutable = !self.current.line_break_before && self.take(Excl);
                    if field.kind == Ident && !self.current.line_break_before && self.take(LParen) {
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
                Star => InfixOp::Mul,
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
