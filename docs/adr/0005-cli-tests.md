# ADR-0005: Test the compiler CLI with Shakva programs and expected output

Date: 2026-12-18

Status: accepted

## Context

The [bootstrap plan](../bootstrap.md) calls for running the same programs
through successive compilers. Embedding Shakva programs in Rust integration
tests ties the suite to Cargo. Checking diagnostic fragments can also miss
changes to highlighted spans and secondary labels.

## Decision

Follow the approach of [rustc's UI tests](https://rustc-dev-guide.rust-lang.org/tests/ui.html).
Use the [CLI test framework](../../tests/README.md) for end-to-end checks
of accepted programs, compiler diagnostics and runtime failures. Keep each
input in a Shakva file alongside its expected output. The [runner](../../tests/run.py)
invokes a selected compiler and checks its exit code and both output streams.

Keep Rust unit tests alongside the implementation for behavior internal to stage0.

## Consequences

The same cases can exercise any compiler with a compatible command line.
Reviewers can see the full diagnostic a user would receive. Formatting
changes can affect many expectations, so review each diff before updating
the files. Running the CLI suite requires Python 3 and a separate step
after building the compiler.
