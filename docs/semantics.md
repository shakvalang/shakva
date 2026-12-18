# Shakva semantics

These rules describe the language alongside the [grammar](shakva.ebnf).
The [bootstrap plan](bootstrap.md) tracks which features stage0 needs.

## Integers

An integer literal has type `Int`. Its precision is arbitrary. For example,
adding one to `9223372036854775807` gives `9223372036854775808`.
The compiler and VM may use machine integers whenever they preserve the
result. Explicit machine integer types are deferred.

## Bindings and assignment

`name := value` introduces an immutable binding. Use `mut name := value`
to allow reassignment. Both simple and compound assignments require a
mutable binding and evaluate to `Unit`.

Scopes are lexical. An inner block may shadow an outer local binding.
Assigning to a name always targets the nearest binding, even when that
binding is immutable and the assignment therefore fails.

```shakva
mut count := 0
if count < 1 {
    count := 10
    println(count)
}
println(count)
```

This prints `10` and then `0` on separate lines. Replacing the inner
declaration with `count = 10` would change the outer binding.

Whether an immutable binding permits mutation of a collection's contents
remains open.

## Evaluation order

Evaluate operands and function arguments from left to right. Precedence,
associativity and parentheses determine how operations group. For example,
`-f() + (g() * h())` calls `f`, then `g`, then `h`. Negation applies to
the result of `f()`.

`and` and `or` skip the right operand when the left determines the result.
Chained comparisons stop at the first false comparison and evaluate each
operand at most once. In `a() < b() < c()`, the two comparisons share the
result of `b()`.

## Standard output

Every file automatically imports `std.core`. Its imported names cannot be
shadowed, even in a nested scope. For example, `println := 42` is a
compile-time error at the declaration, even if the program never calls
`println`.

For an `Int` argument, `print` writes its decimal representation to standard
output. `println` also writes a trailing newline. Both are functions from
`std.core`.

```shakva
print(5)
println(5)
```

This writes `55` followed by one newline.
