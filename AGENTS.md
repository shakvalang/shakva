# Shakva lang

## Project goals

Shakva's primary goal is to be the perfect language for its creator. The creator aims to write all future personal projects in Shakva. Intended uses are as follows (but not limited to):

1. Everyday tools
2. Desktop and web applications
3. Backend services
4. Small indie games.

The long-term goal is self-hosting. The planned compiler target is bytecode for Sylva, a virtual machine to be developed as part of this project.

See the [bootstrap plan](docs/bootstrap.md) for the path to a self-hosted compiler and the checks for each milestone.
Follow the [project conventions](docs/conventions.md) when writing code and tests. Use the rule IDs in reviews.
Use the [CLI test framework](tests/README.md) for user-visible compiler behavior ([D5](docs/adr/0005-cli-tests.md)). Run `cargo build` and `python3 tests/run.py` separately from `cargo test --workspace`. Review changes to expected diagnostics, including source locations and labels.
Consult the [architecture decision records](docs/adr/README.md) when changing compiler architecture. Follow the registry instructions to record new decisions.

## Code navigation

Codex starts CodeGraph through `npx` in trusted checkouts. To build the local
index in a fresh checkout, run `CODEGRAPH_TELEMETRY=0 npx --yes @colbymchenry/codegraph@1.6.7 init -y`
from the repository root. Use `codegraph_explore` for Rust definitions and
references. Search Shakva sources and the grammar directly.

## Language design

Read [The Zen of Shakva](docs/zen.md) before proposing a language change. It records the project's design principles.

See [Shakva semantics](docs/semantics.md) for agreed language behavior and open questions.

Use [the grammar](docs/shakva.ebnf) to look up syntax described so far. Read the comments alongside the productions for trailing lambdas, `match`, `break`, and `do … while`. The comments specify how to resolve cases where the productions alone allow multiple parses.

[shkc/parse.shk](shkc/parse.shk) is a sketch of how a parser might be written in Shakva. It explores possible grammar extensions such as `try … catch`. Both artifacts are partial. The immediate design goal is to use them together to define enough of the grammar for bootstrapping. Ask the author when a sketch leaves a design choice open.
