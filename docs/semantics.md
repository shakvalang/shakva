# Shakva semantics

These rules describe the language alongside the [grammar](shakva.ebnf).
The [bootstrap plan](bootstrap.md) tracks which features stage0 needs.

## Built-in types

| Type | Values | Static meaning |
| --- | --- | --- |
| `any` | All values | Every type is a subtype of `any`. |
| `never` | No values | `never` is a subtype of every type. |
| `unit` | Exactly one value, `()` | A computation can finish normally without producing useful data. |

An `any` parameter accepts every value. Operations still require static
type checking. For example, adding one to the parameter requires proof
that its current value supports addition, such as a successful `is int`
test. The union `T | any` is equivalent to `any`, and `T | never` to `T`.

In a type expression, `()` is a synonym for `unit`. In a value expression,
`()` is the empty tuple. Shakva has no separate `void` type.

`never` can appear anywhere a type is allowed, including as a return type,
in an alias or as a type argument. A function returning `never` cannot
return normally. For example, `type Impossible = never` gives the empty
type another name.

## Aliases and unions

`type A = T` gives an existing type another name. An alias introduces no
new type identity, constructor or namespace. A union `A | B` accepts
values of either member directly. A string literal in a type expression
denotes the type containing exactly that string.

The [lexer sketch](../shkc/lex.shk) groups token kinds using these rules.

```shakva
type Keyword = ...keywords
type LitKind = 'IntLit' | 'FloatLit' | 'StrLit' | 'UnterminatedStrLit'
```

The spread in `...keywords` forms a union of string literal types from a
constant list of spellings. A `LitKind` accepts the string `'IntLit'`
directly. The lexer uses `'UnterminatedStrLit'` to distinguish a missing
closing quote from a complete string literal.

The [nominal types proposal](proposals/nominal-types.md) explores giving
types with the same representation distinct identities.

## Tuples and records

Parentheses group a single type, value or pattern. A trailing comma
distinguishes a one-element tuple `(x,)` from a grouped value `(x)`.
Tuple fields use zero-based indices. Record fields use names. Given
bindings `x` and `y`, `{ y, x }` means `{ y: y, x: x }`.

```shakva
pair := (1, 'a')
pair.0 += 1
(i, s) := pair
```

Here `i` is `2` and `s` is `'a'`. Spreading a tuple in a call, as in
`f(...pair)`, supplies its components as separate arguments in order.

## Patterns and matching

Bindings, function parameters, loop variables and match arms use patterns.
A binding with `:=` must match every possible value of its right-hand side.
Use `match` when a pattern can fail.

Name resolution determines the meaning of a bare identifier in a pattern.
A visible constant tests for that value. Otherwise the identifier binds
a fresh variable, even if this shadows an outer variable. Capitalization
has no effect. To compare against an outer variable, bind a different name
and use a guard. The wildcard `_` matches every value and binds nothing.

Tuple patterns match by position and record patterns by field name.
Patterns can nest. In the following example, `x` and `y` bind the two
components of `position`, and `name` binds the value of the field with
the same name.

```shakva
item := { position: (3, 4), name: 'A' }
{ position: (x, y), name } := item
```

### Exhaustiveness and reachability

`match` tries arms in source order. A guard runs only after its pattern
matches, with the pattern's bindings in scope. A false guard continues
to the next arm.

Every `match` must cover all possible values of its scrutinee at that
point in the program, even when the result is discarded. Missing coverage
is a compile-time error. A provably unreachable arm produces a warning.

```shakva
match value {
    n if n == limit => println(n)
    _ => {}
}
```

Here `limit` is an outer variable. The wildcard covers every value for
which the guard fails. Moving it to the first arm makes the guarded arm
unreachable.

A guarded arm can cover only values for which its guard is guaranteed
to succeed. The first implementation will count only unguarded arms
toward exhaustiveness, even when two guards are complementary. A later
specification will define which proofs are required. The plan is to share
facts about possible values across flow-sensitive typing, match analysis
and future contracts.

## Integers

An integer literal has type `int`. Its precision is arbitrary. For example,
adding one to `9223372036854775807` gives `9223372036854775808`.
The compiler and VM may use machine integers whenever they preserve the
result. Explicit machine integer types are deferred.

## Decimal points and field access

A floating-point literal can end in a dot, as in `123.`. A dot immediately
followed by an identifier start or another dot stays separate. Thus
`123.f()` calls a method on an integer. Use `(123.).f()` or `123.0.f()`
for a float. `123..f()` is invalid. After a field selector, the lexer
reads a decimal integer index, so `pair.0.1` selects two fields.

## Strings

A `str` is an immutable UTF-8 string. String literals use single quotes.
Escape a single quote as `\'` and a backslash as `\\`. A double quote
needs no escape, as in `'He said "hello".'`.
`''`, `'a'` and `'hello'` all have type `str`. Separate `char` and `byte`
types and their literals are deferred.

Strings support `==` and `!=`. The ordering operators `<`, `<=`, `>` and
`>=` are undefined for strings. Iterating over a string yields one `str`
per Unicode scalar value.

The [lexer sketch](../shkc/lex.shk) uses the following proposed operations:

- `text.byteLen()` returns the length in UTF-8 bytes.
- `text.scalarAt(pos)` returns `str | unit`. The result is a string containing
  the single scalar starting at byte offset `pos`, or `()` at the end of
  the string.
- `text.sliceBytes(start, end)` returns the substring in `[start, end)`.
- `text.startsWithAt(spelling, pos)` tests for a prefix at byte offset `pos`.
- `s.isAsciiDigit()` and `s.isAsciiLetter()` require exactly one ASCII
  digit or letter respectively. Both return `false` for `''` and `'123'`.

All offsets must lie on UTF-8 scalar boundaries within the string or at its end.

## Bindings and assignment

`name := value` introduces a variable when the pattern binds `name`.
Variables allow reassignment, including through named and positional fields.
Bindings, simple assignments and compound assignments all evaluate to
`()` and have type `unit`.

Scopes are lexical. An inner block may shadow an outer local binding.
Assignment targets the nearest binding of that name.

```shakva
count := 0
if count < 1 {
    count := 10
    println(count)
}
println(count)
```

This prints `10` and then `0` on separate lines. Replacing the inner
declaration with `count = 10` would change the outer binding.

## Blocks and function results

On normal completion a block yields its last expression. An empty block
yields `()`. A trailing semicolon or newline leaves the result unchanged.
Without an expected result type, infer the result from the reachable
explicit returns and the value produced on normal completion.

```shakva
f := { => 42 }
g := { => 42; }
h := { => _ := f() }
```

Both `f` and `g` have type `() -> int`. The wildcard binding in `h`
evaluates `f()` and discards its result, so `h` has type `() -> unit`.

An explicit `return expr` must supply a value compatible with the function's
result type. Bare `return` means `return ()`. The transfer expressions
`return`, `break`, `continue` and `throw` themselves have type `never`.
A `loop` with no reachable exit also has type `never`.
For example, the `continue` in the [parser sketch](../shkc/parse.shk)
exits the `catch` arm without contributing a value to `stmt`.

### Discarding a function result

When a function declares a `unit` result or a lambda is checked against
a function type returning `unit`, evaluate the final expression for its
effects and return `()` on normal completion. An explicit `return 42`
in that body remains a type error.

An already typed function can also be used where a function returning
`unit` is expected, provided its parameters are compatible. The adapted
call invokes the original function once, preserves its effects and
discards the returned value. The original function keeps its type.

For example, suppose `run` expects a callback of type `() -> unit`.

```shakva
calculate := { => 42 }
run({ => 42 })
run(calculate)
answer := calculate()
```

Both callbacks yield `()` to `run`. The direct call still yields `42`.
This rule applies only to function results. Passing `42` to an ordinary
parameter of type `unit` is a type error.

## Parameters and arguments

An ordinary parameter receives the argument's value in a local binding.
Reassigning the parameter or changing its contents, including fields and
nested collections, leaves the caller's value unchanged.

An `inout` parameter aliases the caller's variable for the duration of the
call. Changes through the parameter take effect immediately. Write `inout`
on both the parameter and the corresponding explicit argument. The argument
must be an assignable variable or a path to one of its fields.

```shakva
add := { inout total, amount =>
    total += amount
}

count := 1
step := 2
add(inout count, step)
println(count)
```

This prints `3`. Both `add(count, step)` and `add(inout count, inout step)`
are compile-time errors because the argument modes disagree with the
parameters. `add(inout 1, step)` fails because a literal cannot be assigned to.

### Method calls

A method call passes the receiver as the first argument to a free function.
The syntax determines how the receiver is passed before overload resolution.

| Method call | Equivalent function call |
| --- | --- |
| `x.f(args)` | `f(x, args)` |
| `x.f!(args)` | `f(inout x, args)` |

The `!` belongs to the call syntax. Both forms look up the name `f`.
An `inout` receiver requires `!` and a value receiver forbids it.
Explicit arguments follow the same rules as in a function call.

In the [lexer sketch](../shkc/lex.shk), `lexer.scanToken!()` means
`scanToken(inout lexer)`, while `lexer.peek()` means `peek(lexer)`.
In the [parser sketch](../shkc/parse.shk), `ctx.errors.push!(e.parseError)`
means `push(inout ctx.errors, e.parseError)`.

### Overlapping arguments

For each call, the compiler must be able to prove that all `inout`
arguments, including the receiver of a `!` call, are disjoint. Otherwise
the call is a compile-time error. A variable overlaps itself and all its
fields. Distinct fields of a record or tuple are disjoint.

```shakva
swap(inout x, inout x)              # Error
x.swap!(inout x)                    # Same error
swap(inout point.x, inout point.y)  # OK
swap(inout pair.0, inout pair.1)    # OK for a pair of integers
```

Ordinary arguments are evaluated by value before the function body runs.
For example, if `count` is `3`, `count.add!(count)` passes `3` as the amount
and updates `count` to `6`.

### Overload resolution

Overload resolution ignores the passing mode of every parameter, including
the receiver, and any `inout` or `!` markers at the call site. Once a
function is selected, the compiler checks the call against its parameter modes.
A mismatch is a compile-time error and never triggers another search.

Which arguments participate in overload resolution remains open.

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

For an `int` argument, `print` writes its decimal representation to standard
output. `println` also writes a trailing newline. Both functions belong to
`std.core` and return `unit`.

```shakva
print(5)
println(5)
```

This writes `55` followed by one newline.
