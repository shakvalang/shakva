# Shakva

Shakva aims to fit its creator's personal projects, including everyday tools,
desktop and web apps, backend services and small indie games. The next goal
is to rebuild the Shakva compiler from its own sources through C. Develop
the planned Sylva VM in Shakva after self-hosting.

## Compiler development

- Check the [bootstrap plan](docs/bootstrap.md) for milestones and their checks.
- Follow the [project conventions](docs/conventions.md) for code and tests.
- Cite convention rule IDs in reviews.
- Before changing compiler architecture, consult the [ADR registry](docs/adr/README.md)
  and follow its instructions to record new decisions.

## Code navigation

- Use `codegraph_explore` for Rust definitions and references.
- Search Shakva sources and the grammar directly.

Codex starts CodeGraph through `npx` in trusted checkouts. Build the local
index from the root of a fresh checkout with

```sh
CODEGRAPH_TELEMETRY=0 npx --yes @colbymchenry/codegraph@1.6.7 init -y
```

## Testing

- Run the focused test first, following the [test conventions](docs/conventions.md#tests).
- Use the [CLI test framework](tests/README.md) for user-visible compiler
  behavior ([D5](docs/adr/0005-cli-tests.md)).
- Review changes to expected diagnostics, including source locations and labels.

Run all checks from the repository root. The CLI suite runs separately from Cargo.

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo build
python3 tests/run.py
```

## Language design

- Read [The Zen of Shakva](docs/zen.md) before proposing a language change.
- Check [Shakva semantics](docs/semantics.md) for agreed behavior and open questions.
- Use the [grammar](docs/shakva.ebnf) for syntax. Its comments resolve ambiguities
  in trailing lambdas, `match`, `break` and `do … while`.
- Read the partial grammar alongside the [parser sketch](shkc/sketches/parse.shk) to
  identify syntax needed for bootstrapping. The sketch explores extensions
  such as `try … catch`.
- Ask the author when a sketch leaves a design choice open.
