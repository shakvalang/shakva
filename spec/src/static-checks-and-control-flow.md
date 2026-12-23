# Static checks and control flow

## Reachability

A branch is *statically unreachable* if the language's rules for
control flow establish that evaluation cannot enter it. All other
branches are considered reachable. Optimizations cannot change
this classification.

Every branch must be well-typed and every use of a name must
resolve to a visible binding site, even in a statically unreachable
branch.

For example, in `if true { 42 } else { unknown }`, name resolution
fails if no binding site for `unknown` is visible in the `else`
branch.

Suppose `square` accepts only integers. The expression
`if true { 42 } else { square('hello') }` is a compile-time error
because the argument to `square` is a string.

## Constant availability

The binding site of a [constant](basic-concepts.md#constants) is
visible within its own definition unless shadowed. The compiler
must verify that the value will be available whenever the name is
evaluated. This check ignores uses in statically unreachable branches.
Failure to establish availability is a compile-time error.

For example, defining `x` as `x + 1` is invalid because computing
the sum requires the value of `x` before it is available. The same
error occurs if the definition immediately calls a function that
returns `x + 1`.

When `x` is defined as `if true { 42 } else { x }`, the use of `x`
in the `else` branch resolves to the constant being defined. The
availability check ignores this use because the branch is statically
unreachable. If the condition can be false, the check fails.

A constant `f` can denote a function that calls `f` recursively.
Creating the function leaves its body unevaluated. By the time
the recursive call reads `f`, the binding has been established.

## Conditional expressions

The inferred type of a conditional expression is the union of the
result types of its reachable branches.

For example, both branches of `if true { 42 } else { 'hello' }` are
well-typed. The `else` branch is statically unreachable, so the
expression has the same inferred type as `42`.

Now suppose both branches of `if condition { 42 } else { return 0 }`
are reachable. The expression `return 0` returns `0` from the enclosing
function and has the [empty type](basic-concepts.md#types). It
contributes no values to the result of the conditional, so the
conditional again has the same inferred type as `42`.
