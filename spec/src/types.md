# Types

## Type algebra

Shakva types form a Boolean algebra ordered by
[subtyping](basic-concepts.md#types). The symbols in this section
are mathematical notation.

The *top type* ⊤ contains every value. Every type is a subtype of ⊤.
The *empty type* ⊥ is a subtype of every type.

For any types *A* and *B*, the following are types.

| Type | Values |
| --- | --- |
| Union *A* ∪ *B* | All values in *A* or *B* or both |
| Intersection *A* ∩ *B* | All values in both *A* and *B* |
| Complement ¬*A* | All values outside *A* |
| Difference *A* ∖ *B* | All values in *A* but not in *B* |

The complement of *A* is taken with respect to ⊤. Thus *A* ∪ ¬*A*
is identical to ⊤, and *A* ∩ ¬*A* is identical to ⊥.

The difference *A* ∖ *B* is identical to *A* ∩ ¬*B*.

For example, let *U* be the unit type and *P* the type of pairs of
integers. The complement ¬*U* contains every value except `()`,
including both `3` and `(3, 4)`. The difference (*P* ∪ *U*) ∖ *U*
is identical to *P*. It contains `(3, 4)` and excludes `3`.

## Singleton types

For every value *v*, there is a *singleton type* whose only value
is *v*. We write this type as {*v*} in mathematical notation.

A value *v* belongs to a type *T* if and only if {*v*} is a subtype
of *T*. Thus {*v*} is the smallest type to which *v* belongs.

For example, the [unit type](basic-concepts.md#types) is the
singleton type of `()`.

Suppose `r` is a reference to a runtime identity.
The singleton type {*r*} exists even though the program cannot use
`r` at compile time. The singleton rule alone does not provide a
[type value](basic-concepts.md#type-values) representing {*r*}.

## Type values and runtime values

The type 𝒯 contains exactly the [type values](basic-concepts.md#type-values).
If a type value represents 𝒯, that value itself belongs to 𝒯.

A value belongs to ℛ if and only if it can exist at runtime.
Every Boolean, integer, floating-point and string value can exist
both at compile time and at runtime.
For example, the integer `42` belongs to ℛ even when computed at
compile time. The complement ¬ℛ contains exactly the
[compile-time-only values](basic-concepts.md#compile-time-and-runtime).

Every type value is compile-time-only, so 𝒯 ∩ ℛ is identical to ⊥.

For example, suppose `t` represents the singleton type {42}.
The integer `42` belongs to ℛ, so {42} is a subtype of ℛ.
The type value `t` belongs to 𝒯. The singleton types {*t*} and
{42} are disjoint.

The union 𝒯 ∪ ℛ is a proper subtype of ⊤. The pair `(42, t)` belongs
to neither 𝒯 nor ℛ. It is a tuple, and its second component prevents
it from existing at runtime.

## Booleans

The Boolean type `bool` contains exactly two distinct values, `true`
and `false`. Thus `bool` is identical to {true} ∪ {false}.

Both Boolean values are distinct from every numeric value. In
particular, `true` is distinct from `1` and `false` is distinct from `0`.

## Integers

The integer type `int` contains exactly the mathematical integers ℤ.
The language imposes no fixed limit on their bit width.

For example, 2⁶⁴ belongs to `int` even though it exceeds the largest
unsigned 64-bit integer.

## Floating-point values

The type `float` contains all normal and subnormal numbers, both
signed zeros and both infinities of the IEEE 754 binary64 format,
and a single NaN (Not a Number) value.

Positive zero and negative zero are distinct `float` values.
Their singleton types {+0.0} and {−0.0} are therefore disjoint,
even though IEEE 754 numerical comparisons treat the zeros as equal.

All binary64 NaN encodings denote the same `float` value. The value
alone cannot identify the original encoding. A program can preserve
the exact encoding by retaining the original eight bytes separately
when it decodes them as a `float`.

The types `float` and `int` are disjoint.
For example, the integer `42` and the floating-point value `42.0`
are distinct values even though they represent the same number.

## Strings

Each value of the string type `str` has a finite sequence of
[Unicode scalar values](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/#D76).
Every such sequence, including the empty sequence, determines exactly
one string.

Strings and [records](#records) are disjoint categories of values.
Since every [list](#list-types) is a tuple, `str` is disjoint from
every list type. In particular, the empty string is distinct from the
empty tuple `()`.

A Unicode scalar value is a Unicode code point outside the surrogate
range U+D800 through U+DFFF. The encoding used to store a string
does not affect its value.

A string preserves the exact sequence of Unicode scalar values from
which it was created. Shakva does not automatically normalize strings.

For example, the Cyrillic letter `ё` can be represented by U+0451
alone or by U+0435 (`е`) followed by U+0308 (combining diaeresis).
These two sequences are canonically equivalent in Unicode and
represent distinct string values in Shakva.

## Records

A *record* is a composite value with a finite collection of *fields*.
Each field holds one component of the record. A record can have both
positional and named fields.

*Positional fields* form an ordered sequence indexed from zero.
*Named fields* have distinct names. Their order has no significance,
and they do not count toward positional indices.

The *shape* of a record consists of its number of positional fields
and its set of field names. Two records are identical if and only if
they have the same shape and the same value at each index and name.

For example, consider a record with positional values `3` and `4`
and a named field `visible` holding `true`. The value at index 1 is
`4` regardless of where `visible` appears among the fields. Exchanging
`3` and `4` changes the record's value but preserves its shape.

A record can exist in a given
[phase](basic-concepts.md#compile-time-and-runtime) if and only if
all its components can exist in that phase.

### Tuples

A *tuple* is a record with no named fields. The record with no fields
is the empty tuple `()`, the [unit value](basic-concepts.md#types).

### Record types

A *record type* specifies a sequence of required positional fields
and a set of required named fields. Each required field has a type.
A record satisfies these requirements if it has all the required
fields and the value at each required index or name belongs to the
corresponding type.

Record types are *closed* by default. The closed form admits exactly
the records that satisfy the requirements and have no additional
fields.

The *open* form must be specified explicitly. It admits all records
that satisfy the requirements, including those with additional
positional or named fields.

For example, consider a record with just two named fields, `x` holding
`3` and `y` holding `4`. Its membership depends on the fields required
by the type and on whether the type allows additional fields.

| Required fields | Closed form | Open form |
| --- | --- | --- |
| `x` and `y`, both of type `int` | Yes | Yes |
| `x` of type `int` | No | Yes |
| `z` of type `int` | No | No |

With no required fields, the closed form denotes the
[unit type](basic-concepts.md#types) and the open form denotes
the type of all records.

### Products and subtyping

A closed record type is the Cartesian product of its field types
restricted to combinations whose values can all exist in a common
phase. A *fixed-length tuple type* is a closed record type with only
positional fields.

For example, the four pairs in (`bool`, `bool`) are `(true, true)`,
`(true, false)`, `(false, true)` and `(false, false)`.

If any required field type is empty, both forms denote ⊥.
A record type can also be empty when all required field types are
nonempty. Suppose `t` is a type value and `r` is a
[reference](basic-concepts.md#references) to a runtime identity.
The value `t` can exist only at compile time and `r` only at runtime.
No phase admits the pair `(t, r)`, so ({*t*}, {*r*}) is identical to ⊥.

The restriction applies to each combination of values. For example,
({*t*} ∪ {42}, {*r*}) contains exactly one pair, `(42, r)`.

A closed record type is a subtype of the open type with the same
field requirements. Removing a required named field or the last
required positional field from an open type produces a supertype.

Record types are covariant in each field. Replacing a field type
with a supertype produces a supertype of the original record type.

Record types distribute over unions in each field. For example,
(*A* ∪ *B*, *C*) is identical to (*A*, *C*) ∪ (*B*, *C*).

## List types

A *list* is a [tuple](#tuples). Its elements are its positional
fields, and its length is the number of those fields.

For any type *T*, the *list type* L(*T*) contains exactly the tuples
of any finite length whose elements all belong to *T*. We use L(*T*)
as mathematical notation. L(⊤) is the type of all tuples.

For example, the pair `(3, 4)` belongs to both (`int`, `int`) and
L(`int`). Every list of integers of length two is a pair of integers,
even when its length becomes known only at runtime.

The empty tuple `()` belongs to every list type. It is the only
tuple whose elements all belong to ⊥, so L(⊥) is identical to the
[unit type](basic-concepts.md#types).

List types are covariant in their element type. L(*A*) is a subtype
of L(*B*) if and only if *A* is a subtype of *B*. If a value *v*
belongs to *A* but lies outside *B*, the one-element tuple (*v*,)
belongs to L(*A*) but lies outside L(*B*).

L(*A*) ∩ L(*B*) is identical to L(*A* ∩ *B*). If *A* and *B* are
disjoint, the only value common to L(*A*) and L(*B*) is the empty
tuple `()`.

A list can contain elements of different types. For example,
`(3, true)` belongs to L(`int` ∪ `bool`) but belongs to neither
L(`int`) nor L(`bool`).

### Fixed-length arrays

For any type *T* and nonnegative integer *n*, the *array type* *T*ⁿ
is the [fixed-length tuple type](#products-and-subtyping) with *n*
fields, each of type *T*. As with every tuple, all elements must be
able to exist in a common phase.

For example, *T*¹ is identical to (*T*,) and *T*² is identical to
(*T*, *T*). The value `(3, 4)` is an array of two integers.

For every *T*, *T*⁰ is the unit type. In particular, ⊥⁰ contains
exactly `()`, while ⊥ⁿ is empty for every positive *n*.

The list type L(*T*) is the union of *T*ⁿ over all nonnegative
integers *n*. Array types of different lengths are disjoint.

Since ⊤ⁿ contains exactly the tuples of length *n*, the intersection
L(*T*) ∩ ⊤ⁿ is identical to *T*ⁿ.

### Variadic tuple types

A *variadic tuple type* specifies a fixed sequence of required
element types and a type for each remaining element. A tuple belongs
to the type if it has all the required elements, each belongs to its
specified type, and every remaining element belongs to the *tail
element type*. The tail may be empty.

In mathematical notation, we write … before the tail element type.
For example, (`bool`, …`int`) contains `(true,)`, `(false, 3)` and
`(true, 3, 4)`. It excludes `()` because the first element is
required and `(true, false)` because the second element must be an
integer.

All elements, including those in the tail, must be able to exist in
a common [phase](basic-concepts.md#compile-time-and-runtime).
Only positional fields are allowed. For example, (`bool`, …⊤)
excludes records with named fields even though the corresponding
[open record type](#record-types) permits them.

With no required elements, (…*T*) is identical to L(*T*).
With one required element of type *T*, (*T*, …*T*) is identical
to L(*T*) ∖ *U*, where *U* is the unit type.

If the tail element type is ⊥, the tail must be empty. For example,
(`bool`, `int`, …⊥) is identical to (`bool`, `int`).

Phase restrictions can also require an empty tail.
Suppose `t` is a type value and `r` is a reference to a runtime
identity. No phase admits both `t` and `r`, so ({*t*}, …{*r*}) is
identical to ({*t*},) even though {*r*} is nonempty.

## Recursive structural types

A path through nested scopes can be represented by `()` for the
root or by a pair of a scope name and the path to its parent.
Let *U* be the [unit type](basic-concepts.md#types). The type
*Path* of these values satisfies

*Path* = *U* ∪ (`str`, *Path*).

For example, `("loop", ("main", ()))` belongs to *Path*.
The pair `("loop", 42)` does not. Each path has finite depth,
but the type imposes no upper bound on that depth. A nonempty
path is a pair even when it contains more than two scope names.

A finite system of equations can define *recursive structural types*.
There is one equation per unknown type. Each right-hand side is
a finite expression built from known types and the unknowns of
the system using unions, record types (including tuples) and
list types. These operations are covariant in each unknown. The usual
[phase restrictions on records](#products-and-subtyping) apply
at every level.

The types defined by the system are its *least solution* under
subtyping. Each type in this solution is a subtype of its
counterpart in every other solution. Equivalently, start with
⊥ for each unknown and apply all equations simultaneously at
each step. A value belongs to a resulting type if and only if
it belongs to that type at some finite step.

For *Path*, the first step admits only `()`. Each further step
adds paths with one more name. Without the root alternative,
the equation *X* = (`str`, *X*) defines ⊥. The equation
*Y* = L(*Y*) admits `()` at the first step because
the [empty tuple belongs to every list type](#list-types).

## Storage types and phases

Let *T* be the declared type of a variable and *P* the type of
all values that can exist in the phase of its identity. The
[storage type](basic-concepts.md#storage-types-and-flow-types)
of that identity is *T* ∩ *P*.

For a runtime identity, *P* is [ℛ](#type-values-and-runtime-values).
A variable declared with type ⊤ therefore has storage type ℛ at
runtime. If *T* ∩ *P* is empty, no value can initialize the identity.

The table illustrates the intersection for several types *T*.
Suppose `r` is a reference to a runtime identity. Its
[singleton type](#singleton-types) contains only `r`, which can
exist only at runtime. Every type value can exist only at compile
time. Integers can exist in both phases.

| *T* | *T* ∩ *P* at compile time | *T* ∩ *P* at runtime |
| --- | --- | --- |
| `int` ∪ 𝒯 | `int` ∪ 𝒯 | `int` |
| `int` ∪ {*r*} | `int` | `int` ∪ {*r*} |
| 𝒯 | 𝒯 | ⊥ |

## Reference types

A *reference type* specifies requirements on a
[reference's permissions](basic-concepts.md#references) and the
[storage type](basic-concepts.md#storage-types-and-flow-types)
of its target identity. A reference belongs to the type if and
only if it meets those requirements. Assignment to the target
preserves this membership.

Suppose `w` is a read-write reference to a variable declared with
type `int`. Explicitly converting `w` to a read-only reference
yields `r`. Both belong to Read(`int`). Reading through either
yields an integer. Only `r` belongs to ReadOnly(`int`), and only
`w` belongs to ReadWrite(`int`). Using `w` as a value of Read(`int`)
preserves its permission to assign.

The table defines three families of reference types in mathematical
notation. Let *S* be the target's storage type and *P* the type of
all values that can exist in the
[phase of the target identity](#storage-types-and-phases).

| Type | Permissions of the reference | Requirement on *S* |
| --- | --- | --- |
| Read(*T*) | Read-only or read-write | *S* is a subtype of *T* |
| ReadOnly(*T*) | Read-only | *S* is a subtype of *T* |
| ReadWrite(*T*) | Read-write | *S* is identical to *T* ∩ *P* |

### Reading through a reference

Read(*T*) guarantees that every value read through the reference
belongs to *T*. ReadOnly(*T*) also excludes assignment through
that reference. Another reference to the same target may still
allow assignment.

Flow analysis may use the target's flow type to narrow the static
type of a particular read. This leaves the reference's membership
in each reference type unchanged.

For example, suppose `r` is a read-only reference to a variable
`x` whose storage type is `int` ∪ `str`.
At a point where the flow type of `x` is `int`, a read through
`r` can have static type `int`. The reference `r` still lies
outside Read(`int`) because `int` ∪ `str` is not a subtype of
`int`. After assigning a string to `x`, reading through the
same reference yields that string.

### Read-write reference types

A read-write reference to a variable declared with type *T* always
belongs to ReadWrite(*T*). Its target's storage type is exactly
*T* ∩ *P*.

For example, suppose a function takes a parameter of type
ReadWrite(⊤) and assigns the string `"hello"` through it. Consider
two runtime variables `x` and `y`, both initialized to `42`.

- If `x` is declared with type ⊤, a read-write reference to `x`
  is a valid argument. After the call, `x` holds `"hello"`.
- If `y` is declared with type `int`, a read-write reference to `y`
  is an invalid argument. Storing a string would violate the
  storage type of `y`.

Now consider a variable declared with type `int` ∪ 𝒯. A read-write
reference to it belongs to ReadWrite(`int` ∪ 𝒯) in either phase.

- A runtime variable with this declaration can hold only integers.
  Its storage type is `int`, so the reference also belongs to
  ReadWrite(`int`).
- A compile-time variable with the same declaration can also hold
  type values. The reference therefore lies outside ReadWrite(`int`).

### Subtyping

Read(*T*) and ReadOnly(*T*) are covariant in *T*. If *A* is a
subtype of *B*, every storage type that is a subtype of *A* is
also a subtype of *B*.

A reference in ReadWrite(*A*) also belongs to ReadWrite(*B*)
if and only if *A* ∩ *P* and *B* ∩ *P* are identical for the
target's phase. Both must equal the same storage type.

ReadOnly(*T*) and ReadWrite(*T*) are disjoint subtypes of Read(*T*).
Their union can be a proper subtype of Read(*T*).

For example, suppose `w` is a read-write reference to a variable
whose storage type is the [singleton type](#singleton-types) {42}.
Every read yields `42`, so `w` belongs to Read(`int`). It lies
outside ReadOnly(`int`) because it allows assignment. It also
lies outside ReadWrite(`int`) because assigning any other integer,
such as `43`, would violate the storage type.

## Function types

Each [function](basic-concepts.md#functions) has a *contract* that
specifies which arguments it accepts and what it guarantees about
the result on normal completion. The contract is part of the
function value.
Passing the function as an argument, returning it from a call or
using it as a value of a supertype preserves its contract.

A function's contract determines which function types it belongs
to. A caller cannot assume a narrower result type merely because
the function body always returns a value of that narrower type.

For example, suppose `port` takes the unit value and always returns
`8080`. A server requires a function that takes the unit value and
guarantees an integer result.

- If `port` declares a result type of `int` ∪ `str`, it fails this
  requirement even though its body always returns an integer.
- If the result type of `port` is declared or inferred to be
  `int`, it meets the requirement.

### Function values and phases

A function *captures* a [binding](basic-concepts.md#names-and-bindings)
when it retains that binding from its enclosing lexical environment.
A function value can exist in a given
[phase](basic-concepts.md#compile-time-and-runtime) if and only if
all its captured bindings meet the following requirements in that
phase.

- For a direct binding, the bound value can exist in the phase.
- For a binding to an identity, the identity belongs to the phase.

A function with no captures can exist in both phases. The phase
in which a function is created imposes no further restriction.
These rules concern where the function value can exist. A call
must also satisfy the rules for evaluation in its phase.

For example, suppose `makeAdder(10)` runs at compile time and
returns a function that adds `10` to its argument. Its only
capture is a direct binding to the integer `10`. The returned
function belongs to [ℛ](#type-values-and-runtime-values) and
can be called at runtime with `32` to produce `42`.

Now suppose `makeCounter()` runs at compile time, initializes
a variable `count` to zero and returns a function that increments
`count`. The function captures the binding to the compile-time
identity of `count`. It is compile-time-only even though every
integer stored in `count` can exist at runtime.

### Compile-time and runtime parameters

A single call expression can supply values for both compile-time
and runtime parameters. A *compile-time parameter* requires its
value to be determined at compile time. The value of a *runtime
parameter* may become known only at runtime.

An expression supplying both groups of parameters describes two
[calls](basic-concepts.md#functions), each with one argument.

1. *Specialization* applies the function at compile time to a
   single argument supplying the compile-time parameters. On
   normal completion it produces a function value.
2. The resulting function takes a separate argument supplying
   the runtime parameters.

For example, specializing `format` with a format string can check
the string and produce a function that formats a score. The score
need only be available when that function is called. Strings can
exist in both phases, but a string read from user input at runtime
is too late to supply the specialization argument.

The two arguments need no common phase. Suppose `t` is a
[type value](basic-concepts.md#type-values) representing `User`,
and `stream` is a reference to a runtime identity. Specializing
`deserialize` with `t` produces a function `readUser` whose result
type is `User`. Calling `readUser(stream)` at runtime supplies
only the reference. Neither call forms the pair `(t, stream)`, which
cannot exist in [either phase](#records).

Using `t` to determine the result type of `readUser` does not
by itself [capture](#function-values-and-phases) the binding
of `t`. If `readUser` retains that binding to use the type value
when called, it is compile-time-only and the runtime call is
invalid.

### Contracts that depend on compile-time values

The argument and result types of a specialized function can
depend on any value supplied to a compile-time parameter,
including an integer, a string, a record or a list. For a given
specialization, both types must be determined at compile time.

For example, specializing `repeat` with a nonnegative integer *n*
produces a function that repeats its integer argument *n* times.
Its contract is `int` → `int`ⁿ in [array notation](#fixed-length-arrays).
For *n* = 3, the argument `42` yields `(42, 42, 42)`. For *n* = 0,
the result type is the unit type.

Both sides of the contract can depend on the same value.
Suppose `label` takes a list of distinct field names at compile
time. For a list of length *n*, the resulting function accepts
an array of *n* integers and returns a [closed record](#record-types)
with exactly those named fields, each of type `int`. Each field
receives the integer at the corresponding position in the array.

Specializing `label` with `("x", "y")` gives a function that
accepts `(3, 4)` and returns a record with `x` holding `3` and
`y` holding `4`. Reversing the names preserves the argument and
result types but exchanges the values assigned to the two fields.

### Checking definitions and specializations

Checks that are independent of the values of compile-time
parameters apply when the definition is checked, even if the
program never specializes it. Checks that require particular
values may be deferred until [specialization](#compile-time-and-runtime-parameters).

During specialization, deferred checks apply only to code that
remains reachable after resolving compile-time control flow.
Each applicable check must succeed, or the specialization is a
compile-time error. A [runtime choice](basic-concepts.md#choosing-a-branch)
keeps both paths for these checks, even if an optimizer can
predict the outcome.

A definition can be valid even if some values of its compile-time
parameter type would make specialization fail. Checking the
definition does not require proving that every specialization
will succeed.

For example, suppose `repeat` declares its compile-time parameter
*n* as `int`. The [array type](#fixed-length-arrays) `int`ⁿ requires
a nonnegative length. Specializing `repeat` with −1 is an error
even if the resulting function would never be called. The
definition itself remains valid.

If the body of `repeat` also binds the string `"hello"` to a
constant declared as `int`, the definition is invalid. Checking
that binding requires no knowledge of *n*.

For example, suppose `serialize` takes a type value `T` at
compile time and a value `x` of the represented type at runtime.
If `T` equals `str`, the function returns `escape(x)` immediately.
Otherwise execution continues with `serializeRecord(x)`, which
requires a record.

- Comparing `T` directly with `str` selects the branch at compile
  time. For `str`, the early return makes `serializeRecord(x)`
  unreachable, so its argument type need not be checked.
- If a Boolean constant holds the comparison result and the
  condition reads that constant at runtime, both paths require
  checking. Specialization for `str` fails because a string
  cannot serve as the record argument.

### Function subtyping

In mathematical notation, *A* → *B* describes functions whose
contracts accept every argument of type *A* and guarantee a
result of type *B* on normal completion of such a call.

Function types are *contravariant* in the argument type and
*covariant* in the result type. For any types *A*, *B*, *C* and
*D*, the following condition suffices for subtyping.

If *C* ⊆ *A* and *B* ⊆ *D*, then (*A* → *B*) ⊆ (*C* → *D*).

A caller expecting *C* → *D* can supply any value of *C*. Each
such value belongs to *A*, so a function of type *A* → *B*
accepts it. If the call completes normally, its result belongs
to *B* and therefore to *D*.

For example, suppose `Event` is the union of `MouseEvent` and
`KeyboardEvent`, and `Result` is the union of `Success` and
`Failure`. A component that requires a handler of type
`MouseEvent` → `Result` can use a handler of type
`Event` → `Success`. The handler accepts every mouse event,
and a success is always a valid result.

### The type of all functions

For every type *T*, ⊥ → *T* contains exactly the function values.
No value belongs to ⊥, so every function satisfies the argument
and result requirements for this type. In particular,
⊥ → ⊥ and ⊥ → ⊤ are identical.

For example, suppose `greet` has the contract `str` → `str`.
It also belongs to ⊥ → `int`. The latter type gives no guarantee
about the result of `greet("Ada")` because `"Ada"` lies outside ⊥.

Knowing only that `f` has type ⊥ → *T* gives a caller no argument
value it can safely supply. Even `f()` supplies the
[unit value](basic-concepts.md#functions) `()`, which lies outside ⊥.

This also shows why the [function subtyping](#function-subtyping)
condition is sufficient but not necessary. For example,
(⊥ → `str`) ⊆ (⊥ → `int`) even though `str` is not a subtype of
`int`.

### Unions of function types

Suppose the static type of `handler` is the union of
`Event` → `int` and `MouseEvent` → `str`. As above, `Event`
includes both mouse and keyboard events. Assume the two kinds
of events are disjoint.

If `m` has static type `MouseEvent`, both alternatives accept it.
The call `handler(m)` is valid and has type `int` ∪ `str`. If
`k` has static type `KeyboardEvent`, the call `handler(k)` is
invalid because only the first alternative guarantees that it
accepts a keyboard event.

If the two argument types were `MouseEvent` and `KeyboardEvent`,
their intersection would be ⊥. No argument value would meet both
requirements.

In general, if `f` has static type (*A* → *B*) ∪ (*C* → *D*),
`f(x)` is valid without narrowing the type of `f` when the static
type of `x` is a subtype of *A* ∩ *C*. This rule gives the call
the result type *B* ∪ *D*.

By [function subtyping](#function-subtyping), each alternative
is a subtype of (*A* ∩ *C*) → (*B* ∪ *D*). The same inclusion
therefore holds for their union.

(*A* → *B*) ∪ (*C* → *D*) ⊆ ((*A* ∩ *C*) → (*B* ∪ *D*)).

### Intersections of function types

Suppose `handle` has static type
(`MouseEvent` → `Point`) ∩ (`KeyboardEvent` → `str`). The same
function satisfies both requirements. On normal completion, it
returns a point for a mouse event and a string for a keyboard
event.

If `e` has static type `Event`, the call `handle(e)` is valid
without first determining which kind of event `e` is. Its result
type is `Point` ∪ `str`. Where the static type of `e` narrows to
`MouseEvent`, the result type of `handle(e)` narrows to `Point`.

In general, if `f` has static type (*A* → *B*) ∩ (*C* → *D*),
`f(x)` is valid whenever the static type of `x` is a subtype of
*A* ∪ *C*. All applicable guarantees hold simultaneously.

| Static type of `x` is a subtype of | On normal completion, `f(x)` belongs to |
| --- | --- |
| *A* | *B* |
| *C* | *D* |
| *A* ∪ *C* | *B* ∪ *D* |
| *A* ∩ *C* | *B* ∩ *D* |

For example, suppose `f` has type
(`Event` → `int`) ∩ (`MouseEvent` → `str`). For a mouse event,
a result would have to belong to both `int` and `str`. Their
intersection is ⊥, so a call with a mouse event
[cannot complete normally](basic-concepts.md#static-typing).

### Declared and inferred types

Explicit annotations fix the corresponding parameter and result
types. Type checking uses these annotations when inferring any
omitted types. Declared and inferred types have the same force
in the contract.

Type checking must infer every omitted parameter and result type
and verify the body against the contract. Failure invalidates
the [definition or specialization](#checking-definitions-and-specializations)
being checked. For every argument the contract admits, every
result on normal completion must belong to the contract's
result type.

For example, suppose a function returns its parameter unchanged.
If the parameter has type `int` ∪ `str`, declaring the result type
as `int` is invalid. The function would return a string for a
string argument. If the parameter has type `int`, both `int` and
`int` ∪ `str` are valid result annotations.

When a parameter type is omitted, type inference uses the declared
result type, if present, to constrain the parameter type through
the function body.

Suppose the same function declares `int` as its result type and
omits the type of its parameter. Since it returns the parameter
unchanged, the parameter type *T* must satisfy *T* ⊆ `int`.
The inferred type is `int`, the greatest solution under subtyping.
A narrower type such as {42} would also satisfy the constraint
but would exclude valid arguments such as `43`.

If an omitted parameter type is unconstrained, its inferred type
is [⊤](#type-algebra). A parameter type is unconstrained if it can
vary over all types independently of the other parameter types
and the result type.

For example, suppose `onClick` has a single parameter `event`,
saves a document and returns `()`. If it ignores `event` and no
other constraint applies, the inferred type of `event` is ⊤.
Both `onClick(42)` and `onClick(())` are valid calls.

### Branches and function contracts

When a function omits its result type, type inference takes the
union of the static types of the results on all statically
reachable paths to normal completion. It computes this union
separately for each
[specialization](#checking-definitions-and-specializations)
after resolving compile-time control flow. A runtime choice
between two such paths includes both result types.

If no path to normal completion is statically reachable, the
union is empty and the inferred result type is ⊥. A function
whose only reachable return expression is the literal `()`
has the [unit type](basic-concepts.md#types) as its result type.

Suppose `panic` has type `str` → ⊥ and the body of `fail` consists
of the call `panic("Missing port")`. This call
[cannot complete normally](basic-concepts.md#static-typing),
so the inferred result type of `fail` is ⊥. If `getPort` returns
a value of static type `int` when a port is configured and calls
`fail` otherwise, its inferred result type is `int`.

For example, suppose `defaultValue` takes a type value `T` at
compile time and omits its result type. Comparisons of `T` with
`int` and `str` select the return path at compile time. The
function returns `0` for `int`, `""` for `str` and `()` otherwise.
Assume the expressions `0` and `""` have static types `int` and
`str`, respectively.

| Choice of `T` | Only reachable result | Inferred result type |
| --- | --- | --- |
| `int` | `0` | `int` |
| `str` | `""` | `str` |
| `bool` | `()` | Unit type |

Type checking can narrow the argument type within each branch.
These refinements do not introduce separate function types into
the inferred contract.

A function definition may explicitly declare an
[intersection of function types](#intersections-of-function-types).
The body must satisfy each constituent *A* → *B* when checked
with argument type *A* and expected result type *B*.

For example, suppose `handle` takes an `Event`. Its mouse event
branch returns coordinates of type `Point` and its keyboard
event branch returns a key of type `str`. Suppose `Point` and
`str` are disjoint.

| Contract of `handle` | Type of `handle(m)` for `m` of type `MouseEvent` |
| --- | --- |
| Inferred `Event` → (`Point` ∪ `str`) | `Point` ∪ `str` |
| Declared (`MouseEvent` → `Point`) ∩ (`KeyboardEvent` → `str`) | `Point` |

If the mouse event branch can also return a string, the inferred
contract stays the same. The declared intersection would make
the definition invalid because the body would fail to satisfy
`MouseEvent` → `Point`.

### Polymorphic contracts

A *polymorphic contract* uses type parameters to express guarantees
that hold for every permitted choice of types. Type checking can
infer such a contract by [generalization](#generalization).

For example, suppose `identity` returns its parameter unchanged
and omits both the parameter type and the result type. The two
types are linked, so the rule for unconstrained parameters does
not apply. The inferred contract is ∀*T*. *T* → *T* in mathematical
notation.

For every type *T*, `identity` accepts arguments of type *T* and
any result on normal completion belongs to *T*. The same function
value can be used with different choices of *T* in different calls.
If `n` has static type `int` and `s` has static type `str`, the
contract guarantees an integer for `identity(n)` and a string
for `identity(s)`.

This guarantee also applies to [singleton types](#singleton-types).
For any argument *v*, take *T* to be {*v*}. The only possible
result on normal completion is *v* itself. This reasoning requires
no [type value](basic-concepts.md#type-values) representing {*v*}.

### Instantiation

In `identity(n)` above, choosing `int` for *T* gives the contract
`int` → `int` for this use of `identity`. In `identity(s)`, choosing
`str` gives `str` → `str`.

*Instantiation* chooses permitted types for the type parameters
of a polymorphic contract. It removes the corresponding quantifier
and substitutes the chosen types for the occurrences it binds.
The substitution preserves the meaning of free type parameters
in the chosen types. The resulting contract is an *instance*
for that use. The function value retains its polymorphic contract.

Instantiation is a static operation. It requires neither a
[type value](basic-concepts.md#type-values) representing the
chosen type nor [specialization](#compile-time-and-runtime-parameters).
It performs no call, creates no state and preserves all
[captured bindings](#function-values-and-phases).

A type chosen for a type parameter can itself be polymorphic.
For example, suppose `42` has static type `int`. By the contract of
[`makePair`](#generalization), the type of `makePair(42)` is
∀*B*. *B* → (`int`, *B*). In `identity(makePair(42))`, inference
chooses this entire type for *T*. If `tag` names the result, the
calls `tag("keyboard")` and `tag(true)` can choose *B* independently.
Their result types are (`int`, `str`) and (`int`, `bool`),
respectively.

### Polymorphism and shared state

A function can return another function with an inferred polymorphic
contract even when calls to the returned function share mutable
state. Instantiation preserves the
[identity](basic-concepts.md#identity-and-state) and
[storage type](basic-concepts.md#storage-types-and-flow-types)
of each shared variable.

For example, suppose `makeCountedIdentity()` initializes a local
integer variable `count` to zero and returns a function `f`. Each
call to `f` increments `count`, prints its new value and returns
the argument unchanged.

The inferred contract of `f` is ∀*T*. *T* → *T*. The choice of *T*
can vary from call to call because the counter always stores an
integer and the result comes from the current argument. The
following calls use the same `f` in sequence.

| Call | Printed value | Result |
| --- | --- | --- |
| `f(42)` | `1` | `42` |
| `f("hello")` | `2` | `"hello"` |

Now suppose each call to `makePrevious()` returns a function `next`
with its own history. On its first call, `next` returns its argument.
On each subsequent call, it returns the argument from the preceding
call. It saves the current argument for the next call.

A single choice of *T* must cover all the arguments stored and
returned by the same `next`. For example, take *T* to be
`int` ∪ `str`. Calling `next(42)` and then `next("hello")` yields
`42` both times. Both results belong to *T*. Choosing `str`
independently for the second call would incorrectly guarantee
a string result.

Let *U* be the [unit type](basic-concepts.md#types). The position
of ∀ determines which calls can use different choices of *T*.

| Function | Inferred contract | Calls that can differ in *T* |
| --- | --- | --- |
| `makeCountedIdentity` | *U* → (∀*T*. *T* → *T*) | Calls to the same `f` |
| `makePrevious` | ∀*T*. *U* → (*T* → *T*) | Separate calls to `makePrevious` |

### Instantiation and subtyping

Suppose `process(make)` calls `make()` once and binds the result
to `handler`. It then uses `handler(42)` as an integer and
`handler("hello")` as a string.

With `makeCountedIdentity`, each call to the same `handler` can
instantiate its contract independently. The calls return `42`
and `"hello"`, respectively.

With `makePrevious`, the choice of *T* applies to the factory
call. Two factory calls can supply separate handlers, one for
integers and one for strings. Passing `makePrevious` to `process`
is invalid. The single handler would return `42` where `process`
requires a string.

Let *I* be `int` → `int`, *S* be `str` → `str` and *U* be the
unit type. Instantiating the contract of `makePrevious` with
`int` and `str` gives *U* → *I* and *U* → *S*, respectively.
If `makePrevious` belonged to both types, the
[intersection rule](#intersections-of-function-types) would
guarantee that the result of a single call belongs to *I* ∩ *S*.
The calls in `process` show why this guarantee would be false.

Instantiation alone does not establish that the function value
belongs to the function type described by an instance. In
particular, a polymorphic contract does not in general denote
the intersection of the function types of all its instances.

### Generalization

Suppose `makePair(first)` returns a function `pair` that takes
`second` and returns `(first, second)`. Neither function has
type annotations. If `first` has static type `int`, the same
`pair` can return a pair of type (`int`, `str`) for a string
argument and a pair of type (`int`, `bool`) for a Boolean argument.

Let *A* and *B* stand for the unknown types of `first` and
`second`. In the contract of `pair`, *A* comes from the captured
binding of `first`. Each use of `pair` can choose *B* independently.
The inferred contracts are

- `pair` within `makePair` — ∀*B*. *B* → (*A*, *B*)
- `makePair` — ∀*A*. *A* → (∀*B*. *B* → (*A*, *B*))

*Generalization* turns unknown types in an inferred function
contract into type parameters. It applies to named functions
and anonymous functions (lambdas). It places a quantifier around
the contract of the function being generalized. It cannot
introduce a quantifier inside the type of a parameter merely
because the body calls that parameter with different arguments.

First apply the rules for
[declared and inferred types](#declared-and-inferred-types)
and solve the constraints for the whole
[inference group](#result-inference-for-recursive-functions).
For example, the unused parameter of `onClick` already has type
⊤ at this point. In `identity`, the same unknown still occurs
as both the argument and the result type.

Generalize each remaining unknown at the innermost function
definition where it occurs free in the contract and both
conditions hold.

- The choice can vary while the types of bindings in the
  environment enclosing the group stay fixed. This includes the
  [storage types](basic-concepts.md#storage-types-and-flow-types)
  of existing identities, even when accessed through references
  or other functions.
- The bodies in the group satisfy their contracts for every
  combination of choices allowed by the inferred constraints.

An occurrence of a type variable is *free* if no quantifier in
the contract binds it. In ∀*B*. *B* → (*A*, *B*), *A* is free
and *B* is bound. The type of `first` fixes *A* for `pair`,
but *A* remains free
in the inferred result of `makePair`. Generalizing `makePair`
binds *A* and leaves the quantifier for *B* in the result.

### Generalization with shared state

Suppose `makeTracker(initial)` initializes a variable `previous`
with `initial` and returns a function `track`. Each call to
`track(value, data)` saves `value` in `previous` and returns
a pair of the old value and the current `data`.

For example, let `track` be the result of `makeTracker(0)` for
integers. The following calls occur in sequence. Assume that
`"keyboard"` and `true` have static types `str` and `bool`,
respectively.

| Call | Result | Static result type |
| --- | --- | --- |
| `track(10, "keyboard")` | `(0, "keyboard")` | (`int`, `str`) |
| `track(20, true)` | `(10, true)` | (`int`, `bool`) |

For this example, let *T* be the common type of `initial`,
`value` and `previous`. Let *D* be the type of `data`. The storage type
of `previous` depends on *T* and stays fixed between calls to
`track`. The choice of *D* is independent of that storage type.
The inferred contract of `makeTracker` is

∀*T*. *T* → (∀*D*. (*T*, *D*) → (*T*, *D*)).

The same rule explains the [two factories](#polymorphism-and-shared-state).
In `makePrevious`, the type of the saved argument must be fixed
for the lifetime of the history, so the factory generalizes it.
In `makeCountedIdentity`, the counter stores integers for every
choice of argument type, so the returned function generalizes
its own argument type.

### Local type inference

Type inference uses information from a definition and its enclosing
context. It treats mutually dependent definitions as a single
[inference group](#result-inference-for-recursive-functions).
The inferred types, which may be polymorphic, must be determined
without constraints from subsequent uses of the defined names
outside the definition or group.

An expression's *expected type* describes the values its context
accepts. For a call to a polymorphic function, type inference can
use both the argument's static type and the call's expected type
to [instantiate](#instantiation) the function's contract.

For example, suppose `register` expects a function of type
`int` → `int`. In `register(makePrevious())`, this expected type
determines *T* as `int`. The same choice follows if a constant
`previous` of declared type `int` → `int` is initialized with
`makePrevious()`.

If the definition of `previous` omits the annotation and supplies
no other constraint, it is invalid. The unit argument of
`makePrevious()` gives no information about *T*. Binding the
result of a call to a constant cannot generalize an unresolved
choice from that call. A later call such as `previous(42)`
cannot supply the missing information.

A constant initialized with `makeCountedIdentity()` needs no
such annotation. The returned function already has the contract
∀*T*. *T* → *T*. The constant retains this type, so each call
can choose its own *T*.

### Covering an argument type

Suppose `duplicate(x)` returns `(x, x)` and has the contract
∀*T*. *T* → (*T*, *T*). Let *X* be `int` ∪ `str` and suppose
`x` has static type *X*.

- With no expected result type, `duplicate(x)` has inferred type
  (*X*, *X*). Choosing *X* for *T* suffices.
- If the context requires (`int`, `int`) ∪ (`str`, `str`), the same
  choice would also admit mixed pairs. Type checking can instead
  use one instance for integers and another for strings. Together
  they guarantee the required result.
- If the context requires (`int`, `int`) alone, the call is invalid.
  The argument may be a string.

A constant declared with type (`int`, `int`) ∪ (`str`, `str`) can
therefore be initialized with `duplicate(x)`. If the declaration
omits the annotation and the constant has inferred type (*X*, *X*),
a [later use](#local-type-inference) cannot change that type.

For a call to a polymorphic function, inference uses a single
[instance](#instantiation) whenever one satisfies the constraints
of the call, including any expected result type. Inference does
not split the argument type merely to obtain a narrower result.

If no single instance suffices, inference may use several
instances. Let *A* be the static argument type. A nonempty
finite family of permitted instances *D*ᵢ → *R*ᵢ is a *finite
cover* of *A* if *A* ⊆ ⋃ᵢ *D*ᵢ. Every possible argument must
belong to at least one of the domains.

A cover guarantees a result of type ⋃ᵢ *R*ᵢ on normal completion.
If the call has expected type *E*, this union must be a subtype
of *E*. If no cover satisfies the constraints, the call is
invalid. Different covers can give the same result type.

[Identical argument types](basic-concepts.md#types) admit the same
covers however they are written. Type checking determines the
instances statically. Evaluation still performs one call with
one argument.

Overlapping domains do not establish an
[intersection of result guarantees](#instantiation-and-subtyping).
For example, two instances of `makePrevious` both accept `()`.
Covering this argument twice cannot give a single returned
handler independent histories for integers and strings.
A cover also cannot resolve an
[unconstrained choice of history type](#local-type-inference).

### Correlated components of an argument

A call can require several instances even without an expected
result type. Suppose [`apply(f, x)`](basic-concepts.md#function-names)
has the declared contract

∀*T*. (*T* → `int`, *T*) → `int`.

Suppose `square` accepts only integers and `length` accepts only
strings. Both return integers. Let `job` hold either `(square, 42)`
or `(length, "hello")`, chosen at runtime. Its static type is

(`int` → `int`, `int`) ∪ (`str` → `int`, `str`).

The call `apply(job)` has type `int`. Choosing `int` for *T* covers
the first alternative and choosing `str` covers the second. Every
instance guarantees an integer. A single choice of *T* would
have to include both integers and strings, requiring each
function to accept both.

Now suppose the function and its argument are chosen independently.
The resulting pair has type

((`int` → `int`) ∪ (`str` → `int`), `int` ∪ `str`).

This type also admits `(square, "hello")`. No instance accepts
that pair, so the call is invalid.

### Distinctions used in inference

In [`apply(job)`](#correlated-components-of-an-argument), replacing
`42` with `43` in the pair `(square, 42)` preserves membership in
the argument type. The same holds for any two integers and any
fixed first component. Replacing `42` with `"hello"` does change
membership for `square`. Inference can therefore distinguish
integers from strings without separating individual integers.

When inferring a [cover](#covering-an-argument-type), two values
are *indistinguishable* for a type parameter if replacing one
with the other at any one relevant position, holding the rest
fixed, preserves whether each typing requirement is met. The
function's contract, the static argument type and any expected
result type determine these requirements before inference chooses
instances.

Indistinguishable values form an equivalence class. Inference
may combine classes when choosing a type for the parameter,
but it must keep each class together. An implementation need
not enumerate the classes.

For example, suppose `x` has static type `int`. Writing this type
as {42} ∪ (`int` ∖ {42}) introduces no distinction for
`duplicate(x)`. Without an expected type, the inferred result
remains (`int`, `int`).

Now let *S* be the [singleton type](#singleton-types) {42} and
*N* be `int` ∖ *S*. Suppose the expected type of `duplicate(x)`
is (*S*, *S*) ∪ (*N*, *N*). The pair `(42, 42)` belongs to this
type, but `(43, 42)` does not. Replacing one integer in *N* with
another preserves membership in either position. The two
instances with *T* equal to *S* and *N* cover the argument type
and guarantee the expected result.

### Inferring a parameter type from calls

Suppose `example(f)` returns `(f(42), f("hello"))` and omits
both the parameter and result types. Assume that `42` and
`"hello"` have static types `int` and `str`, respectively.

If `convert` has static type
(`int` → `str`) ∩ (`str` → `bool`), `example(convert)` has type
(`str`, `bool`). If `square` accepts only integers,
`example(square)` is invalid because the second call supplies
a string.

Let *F* be the unknown type of `f` and let *T* and *K* be the
result types of the first and second calls. The same parameter
must meet both requirements.

- `f(42)` requires *F* ⊆ (`int` → *T*).
- `f("hello")` requires *F* ⊆ (`str` → *K*).

For fixed *T* and *K*, the greatest solution for *F* is the
[intersection](#intersections-of-function-types) of the two
function types. Each call determines one component of the
result. [Generalization](#generalization) binds *T* and *K*
in the contract of `example`, giving

∀*T*, *K*. ((`int` → *T*) ∩ (`str` → *K*)) → (*T*, *K*).

The two result types can be identical. Suppose the same function
is available through a name `g` of static type
(`int` ∪ `str`) → (`str` ∪ `bool`). Both calls remain valid.
This type gives the same guarantee for both arguments, so
`example(g)` has inferred type (`str` ∪ `bool`, `str` ∪ `bool`).

### Result inference for recursive functions

Recursion alone does not require an explicit result type.
For example, suppose two functions parse expressions.

- `parseExpr` returns a result of static type `Sum` or the result
  of calling `parseAtom`.
- `parseAtom` returns a result of static type `Number` or, for
  a parenthesized expression, the result of calling `parseExpr`
  on the text inside the parentheses.

Both functions have inferred result type `Number` ∪ `Sum`.
The order of the definitions and the order in which the branches
are checked do not affect the result.

Two distinct definitions belong to the same *inference group*
if and only if inferring the type of each depends directly or
indirectly on the inferred type of the other. Using a function
as a value can introduce such a dependency just as calling it
can. An explicit annotation fixes the corresponding type and
can break a cycle of dependencies.

Apply the [rule for reachable results](#branches-and-function-contracts)
to the functions in a group together. When the equations for
the omitted result types have the form described in
[Recursive structural types](#recursive-structural-types),
inference chooses their least solution.

For the parser, let *E* and *A* be the result types of `parseExpr`
and `parseAtom`, respectively. The equations are

- *E* = `Sum` ∪ *A*
- *A* = `Number` ∪ *E*

Both types must include `Number` and `Sum`. Choosing their union
for both satisfies the equations. Adding `str` to both would also
satisfy them, but would give callers a weaker guarantee.

If the body of `forever` consists only of the call `forever()`,
its result type *R* satisfies *R* = *R*. The least solution is ⊥.
The same holds for two functions that only call each other and
return the result.

Suppose `scopePath` returns `()` for the root scope. For any
other scope it returns a pair of the scope name, of static type
`str`, and the result of calling `scopePath` on the parent.
The inferred result type is *Path* as defined above. The
definition needs no annotation even though no finite bound on
the depth of the result is known.

Each function body must satisfy its contract. Every recursive
call must also satisfy the contract of the function it calls.
For example, if `parseAtom` accepts only strings, passing
it an integer from `parseExpr` is an error regardless of the
solution to the result type equations.

### Polymorphic recursion

Suppose `countdown(x, n)` declares only the type of `n` as `int`.
It returns `x` when `n` is nonpositive and returns
`countdown(x, n - 1)` otherwise. The inferred contract is
∀*T*. (*T*, `int`) → *T*. The recursive call uses the same *T*
as the enclosing call.

During inference of a function's contract, all uses of that function
within its [inference group](#result-inference-for-recursive-functions)
share the same unknown types. [Generalization](#generalization)
applies only after inference for the whole group. For `countdown`,
it binds *T* in the contract available outside the group.

Suppose `left` and `right` have the same parameter declarations
and base case as `countdown`. Each calls the other with `(x, n - 1)`.
Within the group, each must accept the other's argument type
for `x`, so the two types are identical. Outside the group, each
function has the contract ∀*T*. (*T*, `int`) → *T*. A call to
`left(42, 3)` and a separate call to `right("hello", 2)` can
choose different types for *T*.

If a recursive use requires an independent
[instantiation](#instantiation), the function must have an
explicitly declared polymorphic contract. That contract is
available when checking the function's own body. Each recursive
use can then instantiate it independently. These rules also apply
to mutually recursive functions.

For example, suppose `printBracket` prints a tournament bracket.
It takes a list of entries and a function that labels each entry.
Let *U* be the [unit type](basic-concepts.md#types). Its declared
contract is ∀*T*. (L(*T*), *T* → `str`) → *U*.

To print the next round, `printBracket` groups entries into pairs
and calls itself with the pairs and a new labeling function.
The new function combines the labels of the two entries in a
pair. Choosing (*T*, *T*) for the recursive call gives exactly
the required argument type (L((*T*, *T*)), (*T*, *T*) → `str`).
Passing the original labeling function instead is invalid because
its contract only guarantees that it accepts entries of type *T*.
