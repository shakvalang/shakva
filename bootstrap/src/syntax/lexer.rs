use crate::{
    source_file::{BytePos, Span},
    symbol::SymbolInterner,
    syntax::{Base, LitConstKind, Token, TokenKind},
};
use TokenKind::*;

pub(crate) struct Lexer<'a> {
    rest: &'a str,
    pos: BytePos,
    syms: &'a SymbolInterner,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(input: &'a str, start: BytePos, syms: &'a SymbolInterner) -> Self {
        Self {
            rest: input,
            pos: start,
            syms,
        }
    }

    fn take(&mut self, len: usize) -> &'a str {
        let (prefix, rest) = self.rest.split_at(len);
        self.rest = rest;
        // SourceMap checked the entire file fits the global address space.
        self.pos += BytePos::from(len as u32);
        prefix
    }

    pub(crate) fn next_token(&mut self) -> Token {
        let spaces = self.rest.len() - self.rest.trim_start().len();
        let line_break_before = self.take(spaces).contains(['\n', '\r']);
        let start = self.pos;
        let (kind, len) = match self.rest.chars().next() {
            None => (Eof, 0),
            Some(c) if c == '_' || c.is_alphabetic() => {
                let len = self
                    .rest
                    .find(|c: char| c != '_' && !c.is_alphanumeric())
                    .unwrap_or(self.rest.len());
                let kind = match &self.rest[..len] {
                    "_" => Wildcard,
                    "while" => WhileKw,
                    "if" => IfKw,
                    "else" => ElseKw,
                    "elif" => ElifKw,
                    "true" => TrueKw,
                    "false" => FalseKw,
                    "for" => ForKw,
                    "in" => InKw,
                    "loop" => LoopKw,
                    "do" => DoKw,
                    "return" => ReturnKw,
                    "break" => BreakKw,
                    "continue" => ContinueKw,
                    "match" => MatchKw,
                    "try" => TryKw,
                    "catch" => CatchKw,
                    "finally" => FinallyKw,
                    "throw" => ThrowKw,
                    "and" => AndKw,
                    "or" => OrKw,
                    "not" => NotKw,
                    "ref" => RefKw,
                    _ => Ident,
                };
                (kind, len)
            }
            Some('0'..='9') => (
                Literal(LitConstKind::Int { base: Base::Dec }),
                self.rest.bytes().take_while(u8::is_ascii_digit).count(),
            ),
            Some(':') if self.rest.starts_with(":=") => (Bind, 2),
            Some('+') if self.rest.starts_with("+=") => (PlusEq, 2),
            Some(c) => (
                match c {
                    '+' => Plus,
                    '<' => Lt,
                    '=' => Rebind,
                    ';' => Semi,
                    '(' => LParen,
                    ')' => RParen,
                    '{' => LBrace,
                    '}' => RBrace,
                    ',' => Comma,
                    _ => Unknown,
                },
                c.len_utf8(),
            ),
        };
        let text = self.take(len);
        Token {
            kind,
            sym: self.syms.intern(text),
            span: Span::try_new(start, self.pos).expect("lexer advances monotonically"),
            line_break_before,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_spans_count_utf8_bytes_from_the_file_start() {
        // arrange
        let syms = SymbolInterner::new();
        let mut lexer = Lexer::new("я\n+=", BytePos::from(7), &syms);

        // act
        let name = lexer.next_token();
        let op = lexer.next_token();
        let end = lexer.next_token();

        // assert
        assert_eq!(name.span, Span::try_new(7.into(), 9.into()).unwrap());
        assert_eq!(op.span, Span::try_new(10.into(), 12.into()).unwrap());
        assert!(op.line_break_before);
        assert_eq!(end.span, Span::empty(12.into()));
    }
}
