# Bootstrapping Shakva

The goal is to develop and rebuild the compiler using Shakva itself.
[Use C as the first target](adr/0007-self-host-through-c.md) for both
the Rust compiler (stage0) and its successor written in Shakva. Extend
stage0 only when a specific Shakva source file needs a feature and a
test can check its behavior.

## Milestones

1. **Done — run [iterative Fibonacci](../examples/fibonacci.shk).** Stage0
   compiles and runs the example in one command. With `n := 10` it prints
   `55` followed by a newline.
2. **Done — write the lexer and parser in Shakva.** Stage0 builds both.
   The [CLI suite](../tests/README.md) checks tokens, syntax trees and
   diagnostics against expected output.
3. **Done — resolve names and check types in Shakva for Fibonacci.** The
   [checked tree](../tests/checker/fibonacci.stdout) links each use of
   `a` and `b` to its binding, infers `int` for `next` and shows that the
   loop condition has type `bool`. Tests check diagnostics and source spans
   for an [unknown name](../tests/checker/unknown_name.stderr), a
   [binding outside its scope](../tests/checker/out_of_scope.stderr) and
   [invalid addition](../tests/checker/string_add.stderr).
4. **In progress — emit C from Shakva.** Stage0 builds the
   [generator](../shkc/emit.shk). The CLI suite translates the checked
   Fibonacci program to C, builds it with `cc` and checks the same output
   as in step 1. Next, extend the checker, generator and runtime together
   until they cover the compiler sources. Check the lexer and parser
   against their existing fixtures along the way.
5. **Rebuild the compiler.** Follow the sequence below with the same
   Shakva sources at every stage. Verify that a compiler built by its
   predecessor can repeat the build without Rust.

## Checking self-hosting

Each row compiles the Shakva compiler sources to C and uses a system
C11 compiler (`cc`) to build the next executable.

| Compiler used | Executable produced | Check |
| --- | --- | --- |
| stage0 (Rust) | stage1 | Compile and run Fibonacci with stage1. |
| stage1 (Shakva) | stage2 | Run the compiler test suite with stage2. |
| stage2 (Shakva) | stage3 | Repeat the same tests with stage3. |

Run the last two builds without stage0, Cargo or Rust installed. Use
[the CLI runner](../tests/README.md) with `--compiler` to select each
executable. With deterministic generation, compare the C emitted by
stage1 and stage2 byte for byte with the same inputs and options.

## After self-hosting

Use a previously built Shakva compiler and `cc` for routine development.
A fresh checkout still needs a starting compiler. One option for builds
without Rust is to ship a snapshot of the generated C and its runtime
that can build the current compiler.

Develop the language and standard library in Shakva, then implement
[Sylva](sylva.md) in Shakva using the C backend. Replacing the system C
toolchain would be a separate project.

## Stage0 scope for Fibonacci

Use the [language semantics](semantics.md) for bindings, lexical scopes,
assignment and evaluation order. The example needs decimal integer
literals, `+`, `<`, `while`, `=`, `+=` and
`std.core.println`. The body declares a fresh `next` on each iteration.

For this milestone, stage0 may represent `int` with C's `int64_t`. Reject
out-of-range literals during compilation. Check addition, including `+=`,
before signed overflow can occur. If a result is out of range, stop with
a diagnostic explaining the stage0 limitation. The language still requires
arbitrary precision.

## Stage0 scope for the lexer

[lex.shk](../shkc/lex.shk) walks UTF-8 scalars, retains original spellings
and emits byte spans relative to the supplied global base. The executable
lexer uses a uniform token record. Only string tokens use `terminated`.
The [original sketch](../shkc/sketches/lex.shk) shows the intended union
representation.

Run `cargo build` then `python3 tests/check_lexer.py` to check the raw
tokens at bases 0 and 7. The test also checks progress and byte coverage
on Fibonacci, the compiler sources and both sketches.

## Stage0 scope for the parser

[parseFile](../shkc/parse.shk) takes the file text and its global starting
byte offset. Its result has a `tree` rooted at `File` and an `errors` list.
Only consume the tree when the list is empty. Each node has a `kind`,
`text`, `span` and ordered `children: [Node]`. Spelling is preserved,
including quotes and escapes. For example, an `Infix` node has an operator
in `text` and two operand children. A `Compare` chain alternates operands
and operators so the middle operand appears once.

The Shakva parser recognizes declarations, types, patterns, calls, operators
and control flow, including syntax used only by the
[earlier parser sketch](../shkc/sketches/parse.shk). It stops descending
at 96 nested parses and limits successive operators and suffixes. Recovery
resumes at a line break or semicolon. Parsing checks syntax only.

## Modules and tuples

The Rust compiler builds each command-line file in its own lexical
scope and runs them in order. Use `-o PATH` to keep the executable.
The compiler sources now use explicit relative imports. The Shakva
parser recognizes the [module syntax](modules.md). Its checker and
emitter still target the Fibonacci subset below. The Rust stage0
compiler performs the following checks and emits C for these features.

- Static string-literal imports and local modules, early return, exported
  bindings, aliases, functions and constants. Constants support scalar
  literals, integer arithmetic, constant lists, references and lambdas
  with constant captures.
- Mixed tuples, nested binding patterns, open types and patterns, structural
  matching and positional argument spreading. Open parameters specialize
  at direct calls. Indirect calls project arguments to the declared layout.
  A direct return of an open parameter keeps the caller's extra fields.
  Wider `inout` arguments require a direct named call.
- Named functions with inferred or annotated results, typed lambdas,
  overloads, lexical captures and checked mutable arguments. Recursive
  calls require annotated results. Stage0 can infer an omitted parameter
  from a direct call or a contextual function type. For standalone
  lambdas without context its initial default is `int`.
- C11 tagged unions for different exit types and conditional values.
  Stage0 accepts unguarded structural matches in statement position and
  the existing guarded scalar matches. It supports a single list layer
  over a tuple, `str`, `bool` or `int`. Empty lists require a type context.
- Parameters pass by value unless marked `inout`. A method ending in
  `!` passes a mutable receiver. Overlapping mutable paths are rejected.
- The bootstrap runtime provides `readStdin()`, integer and string output,
  `eprint`, `eprintln` and `exit` (zero for success, nonzero for failure).
  Input strings and list storage live for the process lifetime. Use a
  fresh process per file for large inputs.

See the [run commands](../README.md#parse-shakva-with-shakva) and
[tree tests](../tests/README.md#parser-examples-for-bootstrap).

## Checking Fibonacci in Shakva

After a successful `parseFile`, pass its `tree` to
[`checkFile`](../shkc/check.shk). Use the resulting [typed tree](adr/0008-checked-tree.md)
only when `errors` is empty. Each `Ident` carries the global span of the
declaration it reads or writes. A binding becomes visible after its
initializer. Leaving a loop body restores the enclosing scope.

The checker handles simple bindings and wildcards, `=`, `+=`, `while`,
integer, boolean and string literals, parentheses, integer `+`, a single
integer `<` and calls to `print` and `println`. Bindings, assignments and
loops are supported as statements. Other parsed constructs produce
diagnostics. The checker limits recursive expression visits to 192 levels.
It preserves integer spellings and leaves representation limits to the
backend. See the [checker tests](../tests/README.md#checker-examples-for-bootstrap).

## Generating C in Shakva

Pass the tree from a successful `checkFile` to [`emitC`](../shkc/emit.shk).
It handles the subset above. It checks every integer literal against the
signed 64-bit limit before writing C, including literals in loops that
might never run. The generated runtime checks both `+` and `+=` before
adding. Strings carry a byte count so output preserves embedded NULs.

The generator names each local after its declaration's global byte
offset. It evaluates operands into C temporaries from left to right
and puts the full condition inside the loop. See the
[build commands](../README.md#generate-c-with-shakva) and
[execution tests](../tests/README.md#c-generation).
