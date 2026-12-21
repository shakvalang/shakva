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
of [Shakva](docs/semantics.md). Bindings hold integers. Comparisons are
limited to a single `<` in a `while` condition. Calls are limited to
`print` and `println` with one integer argument. Both assignments and
calls appear as standalone statements.

Use `_ := expr` to evaluate an integer expression and discard its value.
The wildcard binds no name. Checked arithmetic still runs in the initializer.
