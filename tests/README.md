# Shakva CLI tests

Run from the repository root with Python 3, Cargo and a C11 compiler
available as `cc`. The runner uses only the Python standard library.
Run only trusted cases because stage0 executes the compiled programs.

```sh
cargo build
python3 tests/run.py
python3 tests/run.py tests/cli/reject/unknown_name.shk
python3 tests/run.py --compiler target/debug/shkc examples/fibonacci.shk
```

With no file arguments the runner finds every `.shk` under [cli/](cli/)
and each top-level [example](../examples/) with a matching `.stdout` file.
It runs each case from its own directory with a 10-second timeout.

## Add a case

Write a small program under `cli/run/` for success, `cli/reject/` for a
compile error or `cli/runtime/` for a runtime failure. Add at least one
file with the same stem beside it.

- `.stdout` holds the exact program output. Use an empty file for silent success.
- `.stderr` holds the full diagnostic and sets the expected exit code to 1.
  Otherwise the runner expects exit code 0.

A missing stream must be empty. Include both files if a program prints
before failing. The runner compares bytes, including spaces and final
newlines. Review the diff against the intended behavior before changing
an expectation.

## Modules

Keep imported dependencies under [modules/](modules/) so discovery runs
only the entry programs. Imports resolve from each containing source,
including nested `mod.shk` files. The lexer, parser, checker and emitter
drivers each build from one entry file and exercise real imports.

## Lexer examples for bootstrap

[lexer.json](lexer.json) describes the raw output of the
[Shakva lexer](../shkc/lex.shk). Each entry starts with a token kind
and its exclusive end offset in UTF-8 bytes. Only `StrLit` has a third item,
a boolean indicating whether the closing quote was found. For example,
`["StrLit", 4, false]` ends at byte 4 without a closing quote.
The start is the previous end,
initially zero. Slice the original bytes to check the spelling. Add the
file's global start to both offsets to check the span. For example, with
a file starting at 7, the first token of `'я🙂'!=x` spans `[7, 15)`.

Include whitespace, comments and one empty EOF token. The parser later
checks the invalid escape in `'я\q'`. The grammar rules out `123..f()`.
Both examples have well-defined token boundaries.

After `cargo build`, run `python3 tests/check_lexer.py` to check the
grammar's fixed spellings, punctuation prefix order and UTF-8 boundaries.
It builds [tokens.shk](tokens.shk) with the actual lexer and compares the
tokens at global offsets 0 and 7, including a second read at EOF.

## Parser examples for bootstrap

The default `python3 tests/run.py` also runs the lexer corpus and builds
the Shakva parser once with `-o`. [Parser fixtures](parser/) are fed to
that executable on stdin. The same stream and exit checks apply. The
Fibonacci AST lives in [parser/fibonacci.stdout](parser/fibonacci.stdout)
so it can share the input with the execution test. The suite also parses
the compiler and both sketches through the last top-level item.

Run a single parser case with `python3 tests/run.py tests/parser/operators.shk`.

## Checker examples for bootstrap

The default suite also builds the [checker driver](../shkc/check_main.shk)
once and compares both output streams and the exit code. Run just this
pass or select individual inputs with

```sh
python3 tests/run.py --checker
python3 tests/run.py --checker examples/fibonacci.shk tests/cli/reject/string_add.shk
```

Keep expectations in [checker/](checker/). An arrow in a typed tree
points from a name use to the half-open byte range of its declaration.
Errors and notes also use half-open byte ranges. Checker-only cases
have their own `.shk` files here. For a shared input, list its original
path in `frontend` in [run.py](run.py) and use the same stem for the
checker expectation.

## C generation

The default suite builds the [Shakva generator](../shkc/emit_main.shk)
once. For each accepted input it feeds the generated C to
`cc -std=c11 -pedantic-errors`, runs the executable and compares the
exit code and both output streams. Rejected inputs must produce a
diagnostic and no C. Run the entire pass or select individual cases with

```sh
python3 tests/run.py --emit-c
python3 tests/run.py --emit-c examples/fibonacci.shk tests/cli/run/shadowing.shk
```

Add programs with their expected output under [emitter/](emitter/).
To reuse a CLI case, add its path in `emitter_inputs` in [run.py](run.py).
Successful programs share the original output file. Keep backend-specific
diagnostics in `emitter/` and reuse [checker/](checker/) diagnostics for
parse and type errors.
