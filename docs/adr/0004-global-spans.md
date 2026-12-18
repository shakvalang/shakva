# ADR-0004: Use global byte positions in tokens and syntax trees

Date: 2026-12-18

Status: accepted

## Context

A file-relative offset is ambiguous once a diagnostic refers to syntax from several files. Carrying a file ID with every range would repeat it throughout the syntax tree.

## Decision

Represent source ranges in [tokens](../../bootstrap/src/syntax/token.rs) and the [AST](../../bootstrap/src/syntax/ast.rs) with a [`Span`](../../bootstrap/src/source_file/span.rs). Both endpoints are byte positions in the compiler instance’s source map. Start each file one position past the preceding file’s end so even an empty span at EOF identifies its file.

## Consequences

A span needs only two 32-bit positions. To index file text, use [`SourceMap::resolve_span`](../../bootstrap/src/source_file/source_map.rs) to recover the file and its local `FileSpan`. Resolution fails if the range crosses files. All files and their EOF positions must fit in one 32-bit address space.
