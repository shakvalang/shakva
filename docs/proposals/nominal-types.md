# Nominal types

**Status** — Proposal. The [language specification](../semantics.md) and
[grammar](../shakva.ebnf) currently support transparent aliases. The
[lexer](../../shkc/sketches/lex.shk) and [parser](../../shkc/sketches/parse.shk) use string
literal types for token kinds and need no nominal types.

In this proposal, `nominal A := T` is provisional notation for a distinct
type. The declaration syntax remains open. In Shakva, `type A := T` always
introduces a transparent alias.

This sketch predates the [tuple syntax](../semantics.md#tuples-and-records).
Its braced constructors and patterns remain provisional. The active
grammar uses parentheses for structural values and patterns.

## Identity and operations

Two values can share a representation while serving different purposes.
For example, a file ID and a byte offset may both be integers. Giving each
a distinct type lets the compiler catch an accidental substitution.

`nominal A := T` declares a fresh nominal type with representation `T`.
The representation determines the constructor, fields and patterns.
Ordinary nominal declarations introduce no namespace.
There is no implicit conversion in either direction. Operations on `T`
do not automatically apply to `A`.

```shakva
nominal UserId := int
type Id := UserId
type Key := Id | '_'

id := UserId(42)
UserId(n) := id
println(n)
```

This prints `42`. A `Key` accepts `id` and `'_'` but rejects a plain `42`.
Adding `1` to `id` is a type error. The pattern extracts the integer, so
`n + 1` is valid. An ordinary binding `other := id` preserves the type
`UserId`.

Operators, including `==` and `!=`, require explicit definitions for the
nominal type. For example, even `id == id` is a type error until equality
is defined for `UserId`. A transparent alias such as `Id` preserves the
operations of the type it names. Testing a type or matching a constructor
does not invoke an equality operator on the nominal value.

## Unions and empty types

A possible nominal representation of literal tokens illustrates how an
alias groups values and a nominal type wraps them.

```shakva
nominal IntLit := ()
nominal FloatLit := ()
nominal StrLit := { terminated: bool }
type LitKind := IntLit | FloatLit | StrLit
nominal Literal := LitKind
```

`IntLit` and `FloatLit` are distinct even though both have the empty tuple
as their representation. `LitKind` accepts either directly. `Literal` wraps
one `LitKind`, as in `Literal(IntLit)`. Likewise, `nominal A := X | Y` wraps a
value of the existing union `X | Y`. It declares neither `X` nor `Y`.

```shakva
type Impossible := never
nominal A := never
nominal B := never
```

`Impossible` names `never`. The constructors of `A` and `B` each require a
value of type `never`, so neither can produce a value. The two nominal
types retain distinct identities.

## Constructors and fields

Parentheses group a single type, value or pattern. A trailing comma
distinguishes a one-element tuple `(x,)` from a grouped value `(x)`.

| Declaration | Construction | Binding pattern | Fields |
| --- | --- | --- | --- |
| `nominal End := ()` | `End` | `End` | None |
| `nominal Id := int` | `Id(42)` | `Id(n)` | None |
| `nominal Box := (int,)` | `Box(42)` | `Box(n)` | `.0` |
| `nominal Pair := (int, str)` | `Pair(1, 'a')` | `Pair(i, s)` | `.0`, `.1` |
| `nominal Point := { x: int, y: int }` | `Point { x: 1, y: 2 }` | `Point { x, y }` | `.x`, `.y` |

A constructor with data is a first-class function. For example,
`ids := numbers.map(UserId)` applies the constructor to each number.
A declaration with representation `()` provides a constant value.
Write `End` in expressions and patterns. Calling `End()` is an error.

A tuple constructor takes one argument per component. Spread a tuple
explicitly to supply those arguments in order.

```shakva
nominal Pair := (int, str)
args := (1, 'a')
pair := Pair(...args)
pair.0 += 1
Pair(i, s) := pair
```

Here `i` is `2` and `s` is `'a'`. Passing `Pair(args)` supplies only one
argument. Record fields are matched by name. Given bindings `x` and `y`,
`Point { y, x }` means `Point { y: y, x: x }`. Positional initialization
such as `Point { 1, 2 }` is invalid.

To find the fields of a nominal type, expand aliases in its representation
and stop at the first nominal type reached.

```shakva
type Coordinates := { x: int, y: int }
nominal Point := Coordinates
nominal Position := Point

position := Position(Point { x: 1, y: 2 })
Position(p) := position
println(p.x)
```

This prints `1`. The alias `Coordinates` exposes the record fields to
`Point`. The nominal boundary at `Point` makes `position.x` invalid.

## Patterns

A constructor without data, such as `IntLit`, is a visible constant.
A bare occurrence in a pattern matches that constant.

Destructuring a nominal value requires its constructor name. For a `Pair`,
write `Pair(i, s) := pair`. The structural pattern `(i, s) := pair` is a
type error. Similarly, a `Point` requires `Point { x, y }`. The pattern
`{ x, y }` only matches a structural record. Field patterns can nest.

```shakva
nominal UserId := int
nominal User := { id: UserId, name: str }
user := User { id: UserId(42), name: 'Alice' }
User { id: UserId(n), name } := user
```

## Proposed grammar changes

The following alternatives would extend `file_item`, `callee` and `pat`
in the [grammar](../shakva.ebnf).

```ebnf
nominal_decl = "nominal" IDENT ":=" type_expr .
nominal_record_expr = IDENT record_expr .
nominal_pat = IDENT "(" pat { "," pat } [ "," ] ")" | IDENT record_pat .
```

Tuple and single-argument construction use ordinary call syntax. At the
outermost depth before a required body or match arms, the opening brace
starts the body or arms. Parenthesize a record construction in that position.

## Open questions

Syntax for nominal enumerations is deferred. The working proposal allows
an unambiguous constructor name on its own and requires qualification
such as `Color.Red` when names conflict. Union aliases remain transparent.
The syntax for defining operators is also open.
