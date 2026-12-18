# ADR-0002: Compile Shakva to C in stage0

Date: 2026-11-25

Status: proposed

## Context

The first [bootstrap milestone](../bootstrap.md) needs an executable for [iterative Fibonacci](../../examples/fibonacci.shk). Targeting Sylva immediately would put both bytecode generation and a working VM on the path to that first test.

## Decision

Have stage0 emit C and invoke a system C compiler to build the executable. Keep Sylva bytecode as the target for the compiler written in Shakva.

## Consequences

The first programs can run before Sylva exists. Building them requires a C toolchain. If Shakva specifies an argument evaluation order, the generator must enforce it explicitly in C.
