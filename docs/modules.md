# Files and modules

A file and a `mod { ... }` expression each introduce a lexical scope.
Evaluate expressions in source order. A file can be a script or a library.
There is no special `main`. Running a file discards its module value.
The result has no implicit effect on the process exit code.

```shakva
# arithmetic.shk
const scale := 2
pub fn double(x: int) { x * scale }
pub (width, height) := (3, 4)
pub type Point := (x: int, y: int)
pub const version := '1.0'
42
```

```shakva
math := import 'arithmetic'
type Point := math.Point
println(math.double(math.width))
println(math.0)
```

This prints 6 and 42. The [grammar](shakva.ebnf) and
[tuple rules](semantics.md#tuples-and-records) apply equally to
local and imported modules.

## Loading and evaluation

An import is an expression. Resolve its path at compile time relative to
the containing file. A path ending in `.shk` selects that exact file.
Otherwise try both `path.shk` and `path/mod.shk`. Diagnose ambiguity if
both exist. Neither a directory nor a file implicitly includes siblings.
`mod.shk` is an ordinary source file. Reject cycles even in branches that
will not run. Stage0 requires a string literal for the path.

Only reaching the import evaluates the target. Each evaluation creates
an independent instance. The compiler may reuse parsed input, checked
types and generated code. An imported file sees its own definitions and
the implicit `std.core` bindings. A local module can also capture lexical
values. Conditional imports evaluate only the chosen branch.

```shakva
a := import 'arithmetic'
b := import 'arithmetic.shk'
c := a
c.width = 7
c.0 = 0
```

The file runs twice. The assignments change only `c`. Tuples, collections,
function arguments and returns all use the same value semantics. Binding
a module to a public name re-exports it. No selective import is implied.

## Interface and result

The module value is a tuple. Its sole positional field, `.0`, is writable
and holds the computed result. A trailing separator preserves that value.
A body with no expressions yields `()`. Declarations following the last
expression preserve its value. A final binding or
assignment also yields `()`. There is no reserved `result` name.

A top-level `return expr` finishes the nearest file or module. A bare
`return` supplies `()`. Inside a function or lambda the nearest callable
owns the return. Infer a union of results across reachable exits. Every
normal exit, including an early return, must initialize every public
binding and every direct or transitive dependency of an exported function.
Otherwise reject the program. No export becomes optional. A nested
module cannot break or continue an enclosing loop.

Only direct file or module items may use `pub`. Without it names are
private. A public pattern exports every name it introduces. `_` exports
nothing. Concrete type members are available through qualified type
names. Private values may be used to compute public values.

```shakva
type Math := (
    int,
    const version := '1.0',
    type Point := (x: int, y: int),
    width: int,
    height: int,
    fn double(int) -> int
)
type Doubler := (fn double(int) -> int, ...)
fn run(d: Doubler) { d.double(12) }
```

| Member requirement | Guarantee |
| --- | --- |
| `width: int` | Read and replace an integer. |
| `double: (int) -> int` | Read and replace the function. |
| `fn double(int) -> int` | Call or extract a function of the given signature. Replacement through this interface is forbidden. |
| `const version := '1.0'` | The specified compile-time value. |
| `type Point := (x: int, y: int)` | A transparent alias of that exact type. |

A named function, a constant function and a mutable function field may
all satisfy a read-only function requirement. The converse fails for a
writable requirement. The same [call rules](semantics.md#method-calls)
apply to every tuple. Abstract type and constant members are deferred.

## Names and captures

Variables and constants enter ordinary lexical lookup after their
initializer. Type aliases and named functions are visible throughout
their scope. A named function resolves names in its definition environment,
including later declarations there. A later inner declaration hides an
outer one in that function. Reject any call or extraction that can reach
an uninitialized binding, even through mutual calls.

```shakva
fn read() { other() }
fn other() { n }
# Calling read here would access n before initialization.
n := 12
println(read())
```

A `fn` declaration is immutable, allows overloading and mutual recursion,
and may capture runtime values. A lambda is an expression and takes its
environment at creation. Its binding follows the ordinary rules.
A `const` initializer must be compile-time evaluable even for a lambda.
The body of a constant function can perform runtime work.

Read-only captures can escape by value. Stage0 rejects an escaping
read of a public variable, since replacing the exported field could
otherwise leave the captured snapshot out of sync. Assess writes transitively,
including through fields and `inout`. A mutable capture is legal only
when its lifetime is proven local. Reject uncertain escapes through
returns, assignment, storage in aggregates or export. A closure cannot
retain an `inout` alias beyond its call. A function copied out of a
module has no implicit receiver. To update a public field explicitly,
pass it as an `inout` argument.

```shakva
fn multiplier(factor: int) {
    mod {
        pub fn multiply(x: int) { x * factor }
    }
}
twice := multiplier(2)
println(twice.multiply(5))
```

See [stage0 scope](bootstrap.md#modules-and-tuples) for implementation
limits. The executable [compiler entry point](../shkc/main.shk) and
[CLI examples](../tests/cli/run/imports.shk) use these rules.
