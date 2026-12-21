# Shakva

## Run the stage0 example

With Rust, Cargo and a C11 compiler available as `cc`, run this from the
repository root.

```sh
cargo run --quiet -- examples/fibonacci.shk
```

The compiler translates the example to C, builds it in a temporary
directory and runs it. The program prints `55` followed by a newline.
Only run trusted inputs.

Stage0 implements the [Fibonacci subset](docs/bootstrap.md#stage0-scope-for-fibonacci)
of [Shakva](docs/semantics.md). It also supports [string literals](docs/semantics.md#strings),
`byteLen()` and `scalarAt(pos)` for the [lexer milestone](docs/bootstrap.md#stage0-scope-for-the-lexer).

```shakva
text := 'я🙂'
println(text.byteLen())  # 6 UTF-8 bytes
```

The [cursor example](tests/cli/run/scalar_cursor.shk) uses `loop` and
`break` to walk a string. At a UTF-8 byte boundary, `scalarAt(pos)` yields
one scalar as a string or `()` at the end. An invalid offset stops the
program with a runtime error. Stage0 supports a two-arm `match` statement
on this result, with `()` first and a name or `_` second.

Bindings hold integers, strings or `str | unit` results from `scalarAt`.
They keep their type on reassignment.
Comparisons are limited to a single integer `<` in a `while` condition.
Assignments and calls to `print` and `println` are standalone statements.
Both output functions take one integer argument.

Use `_ := expr` to evaluate an expression and discard its value.
The wildcard binds no name. Checked arithmetic still runs in the initializer.
