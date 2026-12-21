# ADR-0001: Write stage0 in Rust

Date: 2026-11-25

Status: accepted

## Context

The [parser sketch](../../shkc/sketches/parse.shk) explores how to write the compiler in Shakva. Running such a parser requires a compiler that can already build it.

## Decision

Write the first compiler, stage0, in Rust. Start with a single [`shkc` crate](../../bootstrap/Cargo.toml). Grow the supported subset as the programs in the [bootstrap plan](../bootstrap.md) need it.

## Consequences

Cargo can build stage0 before Shakva can compile itself. Contributors need a Rust toolchain for this step. As the compiler moves to Shakva, both implementations must agree on the subset used to build the next compiler.
