use crate::{
    source_file::{BytePos, Span},
    symbol::SymbolInterner,
    syntax::{Base, LitConstKind, Token, TokenKind},
};
use TokenKind::*;
use unicode_ident::{is_xid_continue, is_xid_start};

#[derive(Clone)]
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
        let mut line_break_before = false;
        loop {
            let spaces = self.rest.len() - self.rest.trim_start().len();
            line_break_before |= self.take(spaces).contains(['\n', '\r']);
            if !self.rest.starts_with('#') {
                break;
            }
            // Leave the line ending for the next whitespace pass.
            let len = self.rest.find(['\n', '\r']).unwrap_or(self.rest.len());
            self.take(len);
        }
        let start = self.pos;
        let (kind, len) = match self.rest.chars().next() {
            None => (Eof, 0),
            Some(c) if c == '_' || is_xid_start(c) => {
                let len = self
                    .rest
                    .find(|c| !is_xid_continue(c))
                    .unwrap_or(self.rest.len());
                let kind = match &self.rest[..len] {
                    "_" => Wildcard,
                    "import" => ImportKw,
                    "mod" => ModKw,
                    "const" => ConstKw,
                    "type" => TypeKw,
                    "pub" => PubKw,
                    "fn" => FnKw,
                    "inout" => InoutKw,
                    "is" => IsKw,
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
                    _ => Ident,
                };
                (kind, len)
            }
            Some('\'') => string_token(self.rest),
            Some('.') if self.rest.starts_with("...") => (Ellipsis, 3),
            Some('.') => (Dot, 1),
            Some('0'..='9') => (
                Literal(LitConstKind::Int { base: Base::Dec }),
                self.rest.bytes().take_while(u8::is_ascii_digit).count(),
            ),
            Some('!') if self.rest.starts_with("!=") => (Ne, 2),
            Some('=') if self.rest.starts_with("==") => (Eq, 2),
            Some('-') if self.rest.starts_with("->") => (Arrow, 2),
            Some(':') if self.rest.starts_with(":=") => (Bind, 2),
            Some('=') if self.rest.starts_with("=>") => (FArrow, 2),
            Some('+') if self.rest.starts_with("+=") => (PlusEq, 2),
            Some(c) => (
                match c {
                    '|' => Pipe,
                    '*' => Star,
                    '+' => Plus,
                    '-' => Minus,
                    ':' => Colon,
                    '!' => Excl,
                    '[' => LBracket,
                    ']' => RBracket,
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

fn string_token(input: &str) -> (TokenKind, usize) {
    let mut escaped = false;
    let mut len = 1;
    let mut terminated = false;
    for c in input[1..].chars() {
        if matches!(c, '\r' | '\n') {
            break;
        }
        len += c.len_utf8();
        if !escaped && c == '\'' {
            terminated = true;
            break;
        }
        escaped = !escaped && c == '\\';
    }
    (Literal(LitConstKind::Str { terminated }), len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_whole_words_before_matching_keywords() {
        // arrange
        let syms = SymbolInterner::new();
        let cases = [
            ("const", ConstKw),
            ("type", TypeKw),
            ("pub", PubKw),
            ("fn", FnKw),
            ("inout", InoutKw),
            ("is", IsKw),
            ("ref", Ident),
            ("mut", Ident),
            ("_", Wildcard),
            ("_имя", Ident),
            ("pub\u{301}", Ident),
            ("if١", Ident),
            ("\u{301}", Unknown),
        ];
        for (input, expected) in cases {
            let mut lexer = Lexer::new(input, BytePos::from(0), &syms);

            // act
            let word = lexer.next_token();
            let end = lexer.next_token();

            // assert
            assert_eq!(word.kind, expected, "{input:?}");
            assert_eq!(end.kind, Eof, "{input:?}");
        }
    }

    #[test]
    fn only_cr_and_lf_mark_line_breaks_in_trivia() {
        // arrange
        let syms = SymbolInterner::new();
        let cases = [
            ("\u{a0}\u{2028}x", Ident, false),
            ("# я\r\n# second\nx", Ident, true),
            ("# я\rx", Ident, true),
            ("# я", Eof, false),
            ("\n# я", Eof, true),
        ];
        for (input, kind, line_break) in cases {
            let mut lexer = Lexer::new(input, BytePos::from(7), &syms);

            // act
            let token = lexer.next_token();

            // assert
            assert_eq!(token.kind, kind, "{input:?}");
            assert_eq!(token.line_break_before, line_break, "{input:?}");
            assert_eq!(
                token.span.hi(),
                BytePos::from(7 + input.len() as u32),
                "{input:?}"
            );
        }
    }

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
