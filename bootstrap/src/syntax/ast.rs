use crate::{
    source_file::{Span, Spanned},
    symbol::Symbol,
    syntax::{LitConstKind, Token},
};

#[derive(Debug, Default)]
pub struct ShakvaFile {
    pub functions: Vec<Function>,
    pub aliases: Vec<(Token, TypeName)>,
    pub constants: Vec<(Token, Expr)>,
    pub public: Vec<Token>,
    pub imports: Vec<Token>,
    pub exprs: Vec<Expr>,
}

#[derive(Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

/// Named functions and lambdas share parameter and body syntax.
#[derive(Debug)]
pub struct Function {
    pub name: Token,
    pub params: Vec<Param>,
    pub result: Option<TypeName>,
    pub body: Spanned<Body>,
}

/// A value parameter can destructure its input. An inout parameter names one place.
#[derive(Debug)]
pub struct Param {
    pub pattern: Spanned<Pattern>,
    pub inout: bool,
    pub ty: Option<TypeName>,
}

#[derive(Debug)]
pub enum TypeName {
    Name(Token, Vec<Token>),
    List(Box<TypeName>),
    Union(Vec<TypeName>),
    Tuple(Vec<(Token, Member)>, bool),
    Function(Vec<(bool, TypeName)>, Box<TypeName>),
}

#[derive(Debug)]
pub enum Member {
    Field(TypeName),
    Function(TypeName),
    Alias(TypeName),
    Constant(Expr),
}

#[derive(Debug)]
pub enum ExprKind {
    Bool(bool),
    Tuple(Vec<(Token, Expr)>),
    Module(Box<ShakvaFile>),
    Import,

    List(Vec<Expr>),
    Field(Box<Expr>, Token),
    Index(Box<Expr>, Box<Expr>),
    InOut(Box<Expr>),
    Spread(Box<Expr>),
    Bind {
        pat: Spanned<Pattern>,
        init: Box<Expr>,
    },
    Assign {
        place: Box<Expr>,
        op: AssignOp,
        rhs: Box<Expr>,
    },
    Infix {
        lhs: Box<Expr>,
        op: Spanned<InfixOp>,
        rhs: Box<Expr>,
    },
    Prefix {
        op: Spanned<PrefixOp>,
        rhs: Box<Expr>,
    },
    /// A dotted call. Resolution selects a callable member or a free function.
    MethodCall {
        receiver: Box<Expr>,
        args: Vec<Expr>,
        name: Spanned<Symbol>,
    },
    Paren {
        inner: Box<Expr>,
    },
    LitConst(LitConstData),
    Ref(Symbol),
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    If {
        if_branch: Spanned<IfBranch>,
        elif_branches: Vec<Spanned<ElifBranch>>,
        else_branch: Option<Spanned<ElseBranch>>,
    },
    Lambda(Box<Function>),
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<Spanned<MatchArm>>,
    },
    For {
        pat: Spanned<Pattern>,
        iterable: Box<Expr>,
        guard: Option<Box<Expr>>,
        body: Spanned<Body>,
    },
    While {
        cond: Box<Expr>,
        body: Spanned<Body>,
    },
    DoWhile {
        body: Spanned<Body>,
        cond: Box<Expr>,
    },
    Loop {
        body: Spanned<Body>,
    },
    Break {
        expr: Option<Box<Expr>>,
    },
    Continue,
    Try {
        try_block: Spanned<Body>,
        catch_blocks: Vec<Spanned<CatchBlock>>,
        finally_block: Option<Spanned<Body>>,
    },
    Throw {
        expr: Box<Expr>,
    },
    Compare {
        first: Box<Expr>,
        rest: Vec<(Spanned<CompareOp>, Expr)>,
    },
    Return {
        expr: Option<Box<Expr>>,
    },
    Error,
}

#[derive(Debug)]
pub struct IfBranch {
    pub cond: Box<Expr>,
    pub body: Spanned<Body>,
}

#[derive(Debug)]
pub struct ElifBranch {
    pub cond: Expr,
    pub body: Spanned<Body>,
}

#[derive(Debug)]
pub struct ElseBranch {
    pub body: Spanned<Body>,
}

#[derive(Debug)]
pub struct Body {
    pub exprs: Vec<Expr>,
}

#[derive(Debug)]
pub struct MatchArm {
    pub pat: Spanned<Pattern>,
    pub guard: Option<Expr>,
    pub body: Spanned<Body>,
}

#[derive(Debug)]
pub enum Pattern {
    /// Matches the single value of type `unit`.
    Unit,
    Tuple(Vec<(Token, Spanned<Pattern>)>, bool),
    /// Matches any value without binding a name.
    Wildcard,
    Ident(Symbol),
    LitConst {
        op: Option<Spanned<PrefixOp>>,
        data: Spanned<LitConstData>,
    },
}

#[derive(Debug)]
pub struct CatchBlock {
    pub pat: Spanned<Pattern>,
    pub body: Spanned<Body>,
}

#[derive(Debug)]
pub struct LitConstData {
    pub kind: LitConstKind,
    /// Decoded value for strings, original spelling for numbers.
    pub sym: Symbol,
}

#[derive(Debug)]
pub enum InfixOp {
    Or,
    And,
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    IntDiv,
    Pow,
    Error,
}

impl InfixOp {
    pub fn bp(&self) -> (u8, u8) {
        use InfixOp::*;
        match self {
            Or => (1, 2),
            And => (3, 4),
            // (5, 6) is taken by prefix `not`.
            Eq | Ne | Gt | Ge | Lt | Le => (7, 8),
            Add | Sub => (9, 10),
            Mul | Div | Mod | IntDiv => (11, 12),
            // (13, 14) is taken by prefix `-`
            Pow => (16, 15),
            Error => (0, 0),
        }
    }
}

#[derive(Debug)]
pub enum PrefixOp {
    Not,
    Neg,
    Error,
}

impl PrefixOp {
    pub fn bp(&self) -> ((), u8) {
        use PrefixOp::*;
        match self {
            Not => ((), 6),
            Neg => ((), 14),
            Error => ((), 0),
        }
    }
}

#[derive(Debug)]
pub enum CompareOp {
    Eq,
    /// Inequality (`!=`).
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Error,
}

/// Assignment forms supported by stage0.
#[derive(Debug, Clone, Copy)]
pub enum AssignOp {
    Set,
    Add,
}

impl Pattern {
    pub(crate) fn names(&self, span: Span, names: &mut Vec<Token>) {
        match self {
            Self::Ident(sym) => names.push(Token {
                kind: super::TokenKind::Ident,
                sym: *sym,
                span,
                line_break_before: false,
            }),
            Self::Tuple(fields, _) => {
                for (_, p) in fields {
                    p.value.names(p.span, names);
                }
            }
            _ => {}
        }
    }
}
