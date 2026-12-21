# Shakva semantics

These rules describe the language alongside the [grammar](shakva.ebnf).
[Files and modules](modules.md) specifies execution, visibility and captures.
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
return normally. For example, `type Impossible := never` gives the empty
type another name.

## Compile-time constants

`const name := expr` declares a compile-time constant. The compiler must
be able to evaluate the initializer at compile time. For example, the
[lexer](../shkc/sketches/lex.shk) uses the constant list `keywords` both to form a
type and to recognize words.

## Aliases and unions

`type A := T` gives an existing type another name. An alias introduces no
new type identity, constructor or namespace.

```shakva
type Integer := int
type Point := (x: int, y: int)
type Number := int | float
type Callback := (int) -> unit
```

A union `A | B` accepts values of either member directly. A string literal
in a type expression denotes the type containing exactly that string.

The [lexer sketch](../shkc/sketches/lex.shk) groups token kinds using these rules.

```shakva
type Keyword := ...keywords
type NumberKind := 'IntLit' | 'FloatLit'
```

The spread in `...keywords` forms a union of string literal types from a
constant list of spellings. A `NumberKind` accepts the string `'IntLit'`
directly.

A union of records can use a shared field as a discriminant. For example,
the lexer excludes `'StrLit'` from `PlainKind` and uses these records:

```shakva
type PlainToken := (kind: PlainKind, text: str, span: Span)
type StrLit := (kind: 'StrLit', text: str, span: Span, terminated: bool)
type Token := PlainToken | StrLit
```

Both variants expose `kind`, `text` and `span`. The possible values of
`token.kind` form the union `PlainKind | 'StrLit'`. Only the string variant
carries `terminated`. The parser matches the full record to inspect that flag.

The [nominal types proposal](proposals/nominal-types.md) explores giving
types with the same representation distinct identities.

### String literals and control flow

For a local variable introduced by `kind := 'IntLit'` without a type
annotation, the storage type is `str`. Any string can be assigned to it.
At each read, the checker uses the possible values along the paths that
reach that point.

```shakva
kind := 'IntLit'
if fractional {
    kind = 'FloatLit'
}
match kind {
    'IntLit' => println(1)
    'FloatLit' => println(2)
}
```

The two paths reaching the match give `kind` the type `'IntLit' | 'FloatLit'`
there. The match is exhaustive. An unconditional assignment of `'FloatLit'`
before the match would leave only that possibility.

Writing `'IntLti'` in the conditional assignment is legal. The match would
then miss `'IntLti'`. Passing the value at that point to a parameter of
type `TokenKind` would also fail, since the spelling is outside the union.
Assigning an arbitrary `str` removes the earlier restriction to literals.

## Tuples and records

A tuple has an ordered sequence of positional fields and a set of
named fields. A record is a tuple with only named fields. Count only
positional fields when assigning indices starting at zero. Evaluate all
initializers in source order. Reject duplicate field names.

```shakva
x := 10
p := (x:, 20, y: 30, 40)
p.0 += 1
(first, y: height, x: width, second) := p
```

Here `first` is 21, `second` is 40, `height` is 30 and `width` is 10.
In expressions and patterns `x:` abbreviates `x: x`. A single unlabelled
component in parentheses groups a type, pattern or expression. Use
`(x,)` for a singleton. Both `(x: 1)` and `(x:)` have one named field.
`()` is the empty tuple. Braces delimit bodies and lambdas.

Closed types and patterns require exactly the positional count and set
of named members. Type identity also requires identical corresponding
types and member permissions. Named field order and alias spelling do
not matter. A final `...` admits extra fields of either kind. Positional
requirements then match a prefix. In a pattern the rest binds no name.
In a call `f(...pair)` expands a closed, purely positional tuple in index
order, evaluating the tuple once.

```shakva
type Point := (x: int, y: int, ...)
fn move(p: Point) { p.x += 1; p }
a := (x: 3, y: 4, color: 'red')
b := move(a)
(x:, y:, ...) := b
```

Each open parameter has an independent remainder. Inside `move` only
`x` and `y` are accessible. The inferred result keeps the input shape,
including `b.color`. Returning either of two inputs can infer a union of
their shapes. An explicit `-> Point` exposes only the promised fields.
An `inout` argument must also support every possible write, so replacing
an open parameter with a closed pair that loses fields is invalid.

See [modules](modules.md) for type, constant and function members.

## Lists

For bootstrapping, `[T]` denotes a growable list of elements of type `T`.
Whether `[T]` should ultimately denote a list or an array remains open.

The [parser](../shkc/parse.shk) stores a node's children in a field of
type `[Node]`. The literal `[]` can take its element type from the expected list
type. Indexing starts at zero. `xs.len()` counts elements and
`xs.push!(item)` appends one element to the variable `xs`. Lists follow
the [value-copy rules](#bindings-and-assignment).

## Patterns and matching

Bindings, function parameters, loop variables and match arms use patterns.
A binding with `:=` must match every possible value of its right-hand side.
Use `match` when a pattern can fail.

Name resolution determines the meaning of a bare identifier in a pattern.
A visible constant tests for that value. Otherwise the identifier binds
a fresh variable, even if this shadows an outer variable. Capitalization
has no effect. To compare against an outer variable, bind a different name
and use a guard. The wildcard `_` matches every value and binds nothing.

```shakva
const limit := 10
fn show(value) {
    match value {
        limit => println(1)
        _ => println(0)
    }
}
show(7)
```

With the constant in scope, `limit` tests for `10` and this prints `0`.
Remove the constant declaration and the same pattern binds the value
`7` to a new local named `limit`. The match then prints `1` and the
wildcard arm is unreachable. An outer variable named `limit` would also
be shadowed by the pattern.

Tuple patterns match by position and record patterns by field name.
Patterns can nest. In the following example, `x` and `y` bind the two
components of `position`, and `name` binds the value of the field with
the same name.

```shakva
item := (position: (3, 4), name: 'A')
(position: (x, y), name:) := item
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

In the lexer, `peek` returns `str | unit`. Once an unguarded `()` arm
has handled the only `unit` value, the remaining arms can use their
bindings as strings, including in guards such as `c.isNewLine()`.

## Integers

An integer literal has type `int`. Its precision is arbitrary. For example,
adding one to `9223372036854775807` gives `9223372036854775808`.
The compiler and VM may use machine integers whenever they preserve the
result. Explicit machine integer types are deferred.

## Identifiers, whitespace and comments

The first scalar of an identifier must have the [Unicode
`XID_Start` property](https://www.unicode.org/reports/tr31/) or be `_`.
Each further scalar must have `XID_Continue`. For example, `_имя` is an
identifier. A lone `_` is the wildcard. Scan the entire word before
checking the [reserved keywords](../shkc/sketches/lex.shk). Thus `pub` is reserved,
while `public`, `ref` and `mut` are identifiers.

Outside literals and comments, CR, LF and CRLF each produce one newline.
Other scalars with the Unicode `White_Space` property separate tokens
without ending a line. A comment starts with `#` and stops before the
next CR or LF, or at EOF.

## Decimal points and field access

A floating-point literal can end in a dot, as in `123.`. A dot immediately
followed by an identifier start or another dot stays separate. Thus
`123.f()` calls a method on an integer. Use `(123.).f()` or `123.0.f()`
for a float. `123..f()` is invalid. After a field selector, the lexer
reads a decimal integer index, so `pair.0.1` selects two fields.

Like `+`, a selector dot may end a line. Whitespace, comments and line
breaks after the dot preserve the selector. A dot at the start of the
next line cannot continue the preceding expression.

```shakva
pair. # Select the first field, then its second field.
    0.1
```

## Strings

A `str` is an immutable UTF-8 string. String literals use single quotes.
A double quote needs no escape, as in `'He said "hello".'`.
These are the only valid escape sequences. Any other escape is an error.

| Escape | Value |
| --- | --- |
| `\'` | Single quote |
| `\\` | Backslash |
| `\n` | Line feed |
| `\r` | Carriage return |
| `\t` | Horizontal tab |
| `\0` | NUL (U+0000) |

The lexer preserves the original spelling, including the quotes. For
example, `'\0'` occupies four bytes in the source and represents a single
byte in the string. The lexer stops before a line ending even when a
backslash precedes it. A missing closing quote produces a `StrLit` with
`terminated: false`.
The [parser sketch](../shkc/sketches/parse.shk) checks escapes in complete literals
when collecting tokens. In `'я\q'`, the error covers the backslash and
`q` at byte offsets `[3, 5)` relative to the opening quote.

`''`, `'a'` and `'hello'` all have type `str`. Separate `char` and `byte`
types and their literals are deferred.

Strings support `==` and `!=`. The ordering operators `<`, `<=`, `>` and
`>=` are undefined for strings. Iterating over a string yields one `str`
per Unicode scalar value.

The [lexer sketch](../shkc/sketches/lex.shk) uses the following proposed operations:

- `text.byteLen()` returns the length in UTF-8 bytes.
- `text.scalarAt(pos)` returns `str | unit`. The result is a string containing
  the single scalar starting at byte offset `pos`, or `()` at the end of
  the string.
- `text.sliceBytes(start, end)` returns the substring in `[start, end)`.
- `text.startsWithAt(spelling, pos)` tests for a prefix at byte offset `pos`.
- `s.isAsciiDigit()` recognizes one digit from `0` through `9`.
- `s.isXidStart()`, `s.isXidContinue()` and `s.isWhiteSpace()` test the
  corresponding Unicode properties. Like `isAsciiDigit`, these predicates
  return `false` unless the string contains exactly one scalar.

All offsets must lie on UTF-8 scalar boundaries within the string or at its end.

## Bindings and assignment

`:=` introduces bindings. `=` updates an existing variable.

| Syntax | Meaning |
| --- | --- |
| `x := expr` | Introduce a variable when the [pattern](#patterns-and-matching) binds `x`. |
| `const x := expr` | Declare a [compile-time constant](#compile-time-constants). |
| `type X := T` | Declare `X` as a [type alias](#aliases-and-unions) for `T`. |
| `x = expr` | Assign a new value to `x`. |

The `type` keyword makes the right-hand side a type expression. For
example, `type X := Y` looks up a type named `Y`, while `x := y` reads
the value of `y`.

Scopes are lexical. An inner block may shadow an outer local binding.
Assignment targets the nearest binding of that name. Assigning to an
unknown name or a constant is a compile-time error. Variables allow
reassignment through named and positional fields. Pattern bindings,
simple assignments and compound assignments evaluate to `()` and have
type `unit`.

A variable declaration cannot create an alias for another variable.
Initialization and assignment copy records, tuples and collections by
value, including nested collections. Implementations may share storage
as long as changes to one copy are invisible to the other.

```shakva
a := (items: [])
b := a
b.items.push!(42)
```

Here `a.items` is still empty and `b.items` contains only `42`.

The following example illustrates shadowing.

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

## Named functions and function types

Declare a named function with `fn name(parameters) -> ResultType { body }`.
Use `pub fn` for a public function. The result annotation is optional.
The sketches also omit some parameter types. When parameter types must
be written remains open.

```shakva
fn increment(inout n: int) -> unit { n += 1 }
fn makeAdder(x: int) -> (int) -> int { { y => x + y } }
fn answer() { 42 }
```

A lambda uses `{ parameters => body }`. For example, `f := { => 42 }`
introduces a variable holding a lambda. Both `f` and `answer` have type
`() -> int`.

A function type lists parameter types in order, followed by `->` and the
result type. Each parameter's passing mode is part of the type. For example,
`increment` has type `(inout int) -> unit` and cannot be passed to a
parameter of type `(int) -> unit`.

| Type | Meaning |
| --- | --- |
| `() -> R` | No arguments |
| `(unit) -> R` | One argument of type `unit` |
| `(A, B) -> R` | Two arguments |
| `((A, B)) -> R` | One tuple argument |

The arrow associates to the right and binds less tightly than `|`.
For example, `makeAdder` has type `(int) -> (int) -> int`. Its result is
a function of type `(int) -> int`. In `(A) -> B | C` the result is
`B | C`. Write `((A) -> B) | C` to include the function itself in a union.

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
For example, the `continue` in the [parser sketch](../shkc/sketches/parse.shk)
exits the `catch` arm without contributing a value to `item`.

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
In `run({ => return 42 })`, the explicit return is checked against
`unit` and fails. In `f := { => return 42 }` followed by `run(f)`, the
return is checked when inferring `f`'s result type, before adaptation.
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

### Type checking an inout argument

The compiler must prove both directions of the exchange. Every possible
value on entry must be accepted by the parameter. Every value the function
can write through that parameter must fit the caller's storage type. This
includes intermediate writes because changes take effect immediately.
If either proof fails, reject the call.

For example, after `kind := 'IntLit'`, the variable can store any `str`.
It can be passed to an `inout TokenKind` parameter because the current value
is a valid token kind and every token kind is a string. Conversely, passing
a variable restricted to `TokenKind` to an `inout str` parameter requires
proof that all writes stay within `TokenKind`. The type `str` alone gives
no such guarantee.

After a call, the checker must account for possible writes. It cannot
assume that `kind` is still `'IntLit'` if the function could have changed it.
Which proofs the first checker will support remains open.

The alias lasts only for the call. A closure may capture an `inout`
parameter only if the compiler can prove the closure cannot outlive
that call. Returning the closure below would let it write to the
caller's variable after the call has ended.

```shakva
makeSetter := { inout x => { v => x = v } }  # Error
```

### Method calls

For `x.f(args)` consider the callable member `(x.f)(args)` and the free
call `f(x, args)` (UFCS). Evaluate the receiver once. Check arity and
argument types before checking passing modes. Reject two applicable
interpretations as ambiguous and suggest the explicit forms. A missing
member or an unrelated overload does not block the other interpretation.
`x.f!(args)` considers only the free call with a mutable receiver.
The table shows the free-function interpretations.

| Method call | Equivalent function call |
| --- | --- |
| `x.f(args)` | `f(x, args)` |
| `x.f!(args)` | `f(inout x, args)` |

The `!` belongs to the call syntax. Both forms look up the name `f`.
An `inout` receiver requires `!` and a value receiver forbids it.
Explicit arguments follow the same rules as in a function call.

In the [lexer sketch](../shkc/sketches/lex.shk), `lexer.scanString!()` means
`scanString(inout lexer)`, while `lexer.peek()` means `peek(lexer)`.
In the [parser sketch](../shkc/sketches/parse.shk), `ctx.errors.push!(parseError)`
means `push(inout ctx.errors, parseError)`.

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

Evaluating an `inout` argument reserves its path for mutation until the
call finishes. Later arguments may read it by value but cannot modify an
overlapping path. This also applies to the receiver in a `!` call.

```shakva
f(inout x, g(inout x))  # Error even though g runs before the body of f
x.f!(g(inout x))        # Same conflict
f(inout x, g(x))        # Reading x by value is allowed
```

### Overload resolution

Two declarations that differ only in parameter passing modes are a
compile-time error at the declaration, even if neither function is called.

Overload resolution ignores the passing mode of every parameter, including
the receiver, and any `inout` or `!` markers at the call site. Once a
function is selected, the compiler checks the call against its parameter modes.
A mismatch is a compile-time error and never triggers another search.

All argument types participate, including the receiver of a free call.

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
