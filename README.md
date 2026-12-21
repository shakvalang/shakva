# Shakva

The [bootstrap plan](docs/bootstrap.md) tracks progress toward a Shakva
compiler that can rebuild itself through C. The Rust compiler (stage0)
can build a Shakva compiler that translates the Fibonacci example to C11.

## Modules and tuples

Run `cargo run --quiet -- examples/modules.shk` to build and execute
a program using an imported module, a local module and an open interface.
[Files and modules](docs/modules.md) describes the execution model.
The [bootstrap plan](docs/bootstrap.md#modules-and-tuples) lists current limits.

## Generate C with Shakva

Build the [generator](shkc/emit.shk) from the repository root, then use
it to translate one file from stdin. This requires Rust, Cargo and a C11
compiler available as `cc`.

```sh
cargo run --quiet -- shkc/emit_main.shk -o target/emit
target/emit < examples/fibonacci.shk > target/fibonacci.c
cc -std=c11 target/fibonacci.c -o target/fibonacci
target/fibonacci
```

The program prints `55` followed by a newline. The generated C includes
its runtime. On a compilation error, `target/emit` writes diagnostics to
stderr, leaves stdout empty and exits with code 1. It supports the
[Fibonacci subset](docs/bootstrap.md#generating-c-in-shakva).

## Parse Shakva with Shakva

Build the [lexer](shkc/lex.shk), [parser](shkc/parse.shk) and
[tree printer](shkc/main.shk) together from the repository root.
This requires Rust, Cargo and a C11 compiler available as `cc`.

```sh
cargo run --quiet -- shkc/main.shk -o target/parse
target/parse < examples/fibonacci.shk
target/parse < shkc/parse.shk
```

The executable reads UTF-8 from stdin. Each line of output gives a node
kind, its half-open byte range and optional text. Indentation shows the
parent-child relationship. Syntax errors go to stderr with exit code 1.

To consume the tree in another Shakva pass, compile your entry file in
place of `shkc/main.shk`. Import the parser with `parser := import 'parse'`
from that directory and call `parser.parseFile(input, 0)`. See the
[bootstrap scope](docs/bootstrap.md#stage0-scope-for-the-parser).

## Check Fibonacci with Shakva

Build the [checker](shkc/check.shk) and inspect the types and bindings
of the example without running it.

```sh
cargo run --quiet -- shkc/check_main.shk -o target/check
target/check < examples/fibonacci.shk
```

In the output, `Ident 56..57 a : int -> 8..9` means the read of `a` in
`a + b` refers to the integer declared at bytes 8 through 9 (exclusive).
The checker reports errors on stderr and exits with code 1. It supports
the [Fibonacci subset](docs/bootstrap.md#checking-fibonacci-in-shakva).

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
`byteLen()`, `scalarAt(pos)` and `isAsciiDigit()` for the [lexer milestone](docs/bootstrap.md#stage0-scope-for-the-lexer).

```shakva
text := 'я🙂'
println(text.byteLen())  # 6 UTF-8 bytes
```

The [cursor example](tests/cli/run/scalar_cursor.shk) uses `loop` and
`break` to walk a string. At a UTF-8 byte boundary, `scalarAt(pos)` yields
one scalar as a string or `()` at the end. An invalid offset stops the
program with a runtime error. In a `match` on this result, handle `()` first,
then use a name or `_` for each scalar arm. Guards run in order until one
succeeds. The last arm must be unguarded.

The [decimal scanner](tests/cli/run/decimal_digits.shk) uses
`c if c.isAsciiDigit()` to advance past ASCII digits. The predicate is
true only for a string containing exactly one digit from `0` through `9`.

Bindings keep their type on reassignment. Guards and `while`
conditions take booleans. Stage0 supports a single integer `<` comparison.
Both `print` and `println` take one integer or string argument.

Use `_ := expr` to evaluate an expression and discard its value.
The wildcard binds no name. Checked arithmetic still runs in the initializer.
