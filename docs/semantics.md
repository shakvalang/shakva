# Shakva semantics

These rules describe the language alongside the [grammar](shakva.ebnf).
The [bootstrap plan](bootstrap.md) tracks which features stage0 needs.

## Type declarations

`type A = T` gives a type expression another name. An alias introduces no
value or constructor. A union accepts values of any member directly.
Alias expansion follows other aliases and stops at nominal types.

`type A :=` introduces a fresh nominal type and declares one or more
constructors. The first `|` is optional. Both `type A := Foo` and
`type A := | Foo` declare a single constructor `Foo` without data.

```shakva
type UserId := UserId(int)
type Id = UserId
type Key = Id | '_'
```

Here `UserId(42)` constructs a value of type `UserId`. Expanding `Id`
preserves that identity, so `Key` accepts `UserId(42)` and `'_'` but
rejects a plain `42`.

A constructor takes zero or one value. In `type A := Foo | Bar`,
`Foo` and `Bar` are two constructors without data. In
`type A := Wrap(Foo | Bar)`, the single constructor `Wrap` accepts a
value of either existing type `Foo` or `Bar`.

The [lexer sketch](../shkc/lex.shk) combines these forms.

```shakva
type LitKind :=
    | IntLit
    | StrLit { terminated: bool }

type SpecialToken := Ident | Literal(LitKind)
type TokenKind = SpecialToken | 'if' | '_'
```

`StrLit { terminated: false }`
passes one record. `Literal` takes one `LitKind`. The alias `TokenKind`
includes `SpecialToken` with its identity intact. In `type Keyword = ...keywords`,
`...` forms a union of string literal types from a constant list of spellings.

## Integers

An integer literal has type `int`. Its precision is arbitrary. For example,
adding one to `9223372036854775807` gives `9223372036854775808`.
The compiler and VM may use machine integers whenever they preserve the
result. Explicit machine integer types are deferred.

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
- `text.scalarAt(pos)` returns `Some(s)` for the single scalar starting at
  byte offset `pos`, or `None` at the end of the string.
- `text.sliceBytes(start, end)` returns the substring in `[start, end)`.
- `text.startsWithAt(spelling, pos)` tests for a prefix at byte offset `pos`.
- `s.isAsciiDigit()` and `s.isAsciiLetter()` require exactly one ASCII
  digit or letter respectively. Both return `false` for `''` and `'123'`.

All offsets must lie on UTF-8 scalar boundaries within the string or at its end.

## Bindings and assignment

`name := value` introduces a binding. All bindings allow reassignment.
Both simple and compound assignments evaluate to `Unit`.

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
fields. Distinct fields of a record are disjoint.

```shakva
swap(inout x, inout x)              # Error
x.swap!(inout x)                    # Same error
swap(inout point.x, inout point.y)  # OK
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
output. `println` also writes a trailing newline. Both are functions from
`std.core`.

```shakva
print(5)
println(5)
```

This writes `55` followed by one newline.
