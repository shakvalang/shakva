# Architecture decision records

| Number | Decision | Status |
| --- | --- | --- |
| 0001 | [Write stage0 in Rust](0001-stage0-rust.md) | accepted |
| 0002 | [Compile Shakva to C in stage0](0002-stage0-c.md) | [superseded by ADR-0007](0007-self-host-through-c.md) |
| 0003 | [Share source files across concurrent readers](0003-shared-source-files.md) | accepted |
| 0004 | [Use global byte positions in tokens and syntax trees](0004-global-spans.md) | accepted |
| 0005 | [Test the compiler CLI with Shakva programs and expected output](0005-cli-tests.md) | accepted |
| 0006 | [Lower checked stage0 expressions to C temporaries](0006-stage0-lowering.md) | accepted |
| 0007 | [Self-host the Shakva compiler through C](0007-self-host-through-c.md) | accepted |
| 0008 | [Pass a checked tree to the Shakva backend](0008-checked-tree.md) | proposed |
| 0009 | [Compile each module to a repeatable initializer](0009-module-initializers.md) | proposed |

## Adding a decision

Record one choice per file. Explain why it matters and what it costs. Link to the relevant code or plan. Keep the record to one page.

Use the next unused number in `NNNN-short-title.md` and add a row above in the same pull request. Never reuse a number. In discussion, `D4` means `ADR-0004`.

```md
# ADR-NNNN: <decision>

Date: YYYY-MM-DD

Status: proposed

## Context

## Decision

## Consequences
```

Mark an agreed proposal `accepted` in both places. Preserve the reasoning of accepted records. To replace one, write a new ADR that links back to it. Once the replacement is accepted, mark the old record and its row `superseded by ADR-NNNN` with a link to the replacement.
