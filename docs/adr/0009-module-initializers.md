# ADR-0009: Compile each module to a repeatable initializer

Date: 2026-12-22

Status: proposed

## Context

The [execution model](../modules.md) requires independent file scopes,
fresh state and effects at every import. Stage0 previously concatenated
declarations from all command-line inputs into one package. The compiler
itself needs the same lexer and syntax types in multiple passes.

## Decision

[Load the import graph](../../bootstrap/src/query/modules.rs) before C
emission. Reuse a parsed file by canonical path. Compile dependencies
first. Each file initializer returns a tuple by value. Call it when
evaluating the import expression. A local module uses the same exit
checks and tuple construction in the enclosing lexical scope.

Keep [D6](0006-stage0-lowering.md) evaluation order. For an open
parameter, specialize direct calls to the argument layout while limiting
member access to the interface. An extracted function pairs a typed C
entry point with an environment. Copy escaping read-only captures into
process-lifetime storage. Direct calls can borrow their lexical
dependencies. Reject escaping mutable captures.

## Consequences

The [Shakva drivers](../../shkc/main.shk) build from individual entry
files. Repeated imports pay initialization costs, including for diamond
dependencies. Specialization increases C source size. Closures have
the same process-lifetime allocation limit as the bootstrap runtime.
A future self-hosted compiler can change the representation without
changing observable copy or evaluation rules.
