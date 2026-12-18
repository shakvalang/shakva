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
