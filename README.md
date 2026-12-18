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

## CLI tests

Build once, then run all cases or name individual files. The runner uses
only the Python 3 standard library.

```sh
cargo build
python3 tests/run.py
python3 tests/run.py --compiler target/debug/shkc tests/cli/unknown_name.shk
```

Add a trusted `.shk` program under `tests/cli/` and put its expected output
beside it. For example, [print.shk](tests/cli/print.shk) prints the contents
of [print.stdout](tests/cli/print.stdout) and exits with code 0.
A `.stderr` file implies exit code 1. Include both files if a program prints
before failing. Each missing stream must be empty. For a silent success,
create an empty `.stdout` file.

The runner invokes `shkc` from the case directory with the source filename,
compares both streams byte for byte (including final newlines), and reports
a diff on mismatch. Each case has a 10-second timeout.
