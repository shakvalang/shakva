# ADR-0007: Self-host the Shakva compiler through C

Date: 2026-12-21

Status: accepted

## Context

[ADR-0002](0002-stage0-c.md) chose C for stage0 and Sylva bytecode for
the compiler written in Shakva. That sequence requires a working VM and
a bytecode backend before the compiler can rebuild itself. Stage0 can
already build the [lexer](../../shkc/lex.shk) and
[parser](../../shkc/parse.shk) through C.

## Decision

Keep C as the target for stage0 and use it as the first target for the
compiler written in Shakva. Use a system C11 compiler to build each
executable in the [bootstrap sequence](../bootstrap.md#checking-self-hosting).
Defer [Sylva](../sylva.md) until the compiler can rebuild itself.

## Consequences

Compiler development can proceed in Shakva without Rust once a working
Shakva compiler is available. The new backend must preserve Shakva's
[evaluation order](../semantics.md#evaluation-order) in C and provide the
runtime operations used by the compiler. We retain a C toolchain dependency
and need a starting compiler or generated C to build from scratch.
