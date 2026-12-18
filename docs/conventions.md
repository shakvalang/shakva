# Project conventions

These conventions apply to new and changed code. Rust examples refer to the
[stage0 compiler](../bootstrap/src/lib.rs). Keep rule IDs stable when moving
rules. Give each new rule the next unused number. Never reuse a retired rule ID.

## Code

| # | Rule |
| --- | --- |
| C1 | Give each item the narrowest visibility its callers need. Keep fields private when callers must go through a constructor to preserve an invariant. For example, [`Span::try_new`](../bootstrap/src/source_file/span.rs) checks that the endpoints are ordered. |
| C2 | Document public APIs with `///`. Describe behavior and any preconditions, errors or panics callers need to know about. Use `//` inside functions to explain why a choice matters. |
| C3 | Name constants that carry domain meaning. When a literal makes the intent clearer, choose a representation that shows it, such as `'\0'` for the NUL character. |
| C4 | Make choices clear at call sites. Prefer named operations or an enum when a Boolean argument would leave the reader guessing what `true` means. |
| C5 | Keep units and coordinate systems explicit. Use [`BytePos` and `FileBytePos`](../bootstrap/src/source_file/pos.rs) for global and file-relative byte positions respectively. [Resolve a global span](adr/0004-global-spans.md) before indexing file text. |
| C6 | Report invalid source through diagnostics. Reserve panics for broken compiler invariants. In each `expect` message, state the invariant that makes failure unexpected. For example, [`SourceMap`](../bootstrap/src/source_file/source_map.rs) uses `"adding a checked file length preserves span order"`. |
| C14 | Prefer types that make invalid states unrepresentable. For example, use an enum for mutually exclusive states. |
| C15 | Keep error detection separate from diagnostic output. Record diagnostics in [`DiagCtx`](../bootstrap/src/diag/ctx.rs) and leave formatting and output to the driver. |

## Tests

| # | Rule |
| --- | --- |
| C7 | Put Rust unit tests in a `#[cfg(test)] mod tests` alongside the implementation. |
| C8 | Give each test one behavior to check. |
| C9 | For a bug fix, add a regression test with the smallest input that reproduces the failure. Check the observable result, including the diagnostic and its span for invalid input. |
| C10 | Across the source position test suite, cover multibyte UTF-8 text, files with nonzero starting positions, and empty spans at EOF that distinguish adjacent files ([D4](adr/0004-global-spans.md)). |
| C11 | Coordinate concurrent tests with barriers or channels. For example, to test [concurrent file registration](adr/0003-shared-source-files.md), synchronize the loaders after both miss the cache and check that both receive the same file ID and range. Avoid timing assumptions based on sleeps. |
| C12 | Separate the arrange, act and assert phases with blank lines. Label them with `// arrange`, `// act` and `// assert` comments. |
| C13 | Use table-driven tests for cases that differ only in input and expected output. Include the failing input in the assertion message. |
| C16 | Test observable behavior. Avoid coupling assertions to implementation details. |

Run the focused test first, then `cargo test --workspace` from the repository
root. Check Rust formatting with `cargo fmt --all -- --check`.
