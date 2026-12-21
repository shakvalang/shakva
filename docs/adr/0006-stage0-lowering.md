# ADR-0006: Lower checked stage0 expressions to C temporaries

Date: 2026-12-21

Status: proposed

## Context

The [Shakva parser](../../shkc/parse.shk) calls mutually recursive
functions with mutable arguments. A later argument can modify a variable
read by an earlier one. C does not specify argument evaluation order.
The Fibonacci compiler used separate expression trees for integers,
booleans, strings and scalars.

## Decision

Have the [stage0 analyzer](../../bootstrap/src/query/analyze.rs) resolve
declarations first and lower each expression to a typed C temporary as it
checks the body. Materialize ordinary arguments from left to right and
reserve paths for mutable arguments. Emit short-circuit operands inside
the conditional block that evaluates them. Discard the entire translation
on a diagnostic.

## Consequences

The [generator](../../bootstrap/src/query/codegen.rs) needs no separate
tree for each new type. Temporaries increase generated source size and
stack use. The checker now depends on C emission. The Shakva compiler
can choose its own representation for Sylva independently.
