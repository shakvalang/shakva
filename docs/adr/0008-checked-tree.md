# ADR-0008: Pass a checked tree to the Shakva backend

Date: 2026-12-21

Status: proposed

## Context

[Stage0](0006-stage0-lowering.md) emits C while checking expressions.
The [bootstrap plan](../bootstrap.md) calls for testing name lookup
and type inference in Shakva before implementing its C generator.
The parser recognizes more constructs than this first checker supports.

## Decision

Have [checkFile](../../shkc/check.shk) build a separate typed tree.
Each local use records the declaration's global span, so a generator
can distinguish shadowed names without repeating lookup. Put the
comparison operator and built-in callee directly on the checked node,
leaving its operands or arguments as children. Consumers must reject
the result if parsing or checking produced any errors.

## Consequences

The [checker tests](../../tests/checker/) can inspect types and
resolutions independently of C output. Keeping both trees costs memory.
Declaration spans identify source bindings within one compilation.
Compiler-generated bindings without distinct source locations will
need another way to establish identity.
