# Lexical structure

## Source text

A *character* is a Unicode scalar value.

Source text is a sequence of characters encoded in [UTF-8](https://en.wikipedia.org/wiki/UTF-8).

Source text is not normalized. For example, the single character `é` (U+00E9) is distinct from the sequence `e` (U+0065) followed by a combining acute accent (U+0301).

## Tokens

A *token* is a lexical unit of a program.

There are four classes of tokens:

- Identifiers
- Keywords
- Literals
- Operators and punctuation

When the source text is divided into tokens, the next token is the longest sequence of characters that forms a valid token.

## Whitespace

*Whitespace* consists of spaces (U+0020), horizontal tabs (U+0009) and newlines.

A *newline* is a line feed (U+000A), a carriage return (U+000D), or a carriage return immediately followed by a line feed. The latter sequence constitutes a single newline.

Whitespace separates tokens and is otherwise ignored.

## Comments

## Identifiers

## Keywords

## Literals

## Operators and punctuation
