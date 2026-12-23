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

Types are themselves values, so they too have singleton types.
The only value of {42} is the integer `42`. The only value of
{{42}} is the type {42}. These two singleton types are disjoint.

## The type of all types and the type of runtime values

A value belongs to 𝒯 if and only if it is a type. In particular,
𝒯 itself belongs to 𝒯.

A value belongs to ℛ if and only if it can exist at runtime.
For example, the integer `42` belongs to ℛ even when computed at
compile time. The complement ¬ℛ contains exactly the
[compile-time-only values](basic-concepts.md#compile-time-and-runtime).

Every type is a compile-time-only value, so 𝒯 ∩ ℛ is identical to ⊥.
For example, the singleton type {42} belongs to 𝒯 and is a subtype
of ℛ because its only value, `42`, belongs to ℛ.

The union 𝒯 ∪ ℛ is a proper subtype of ⊤. For example, the pair
`(42, int)` belongs to neither 𝒯 nor ℛ. The pair is a tuple, and
its second component, the [integer type](#integers) `int`, prevents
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

The values of the string type `str` are exactly the finite sequences of
[Unicode scalar values](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/#D76),
including the empty sequence.

A Unicode scalar value is a Unicode code point outside the surrogate
range U+D800 through U+DFFF. The encoding used to store a string
does not affect its value.

A string preserves the exact sequence of Unicode scalar values from
which it was created. Shakva does not automatically normalize strings.

For example, the Cyrillic letter `ё` can be represented by U+0451
alone or by U+0435 (`е`) followed by U+0308 (combining diaeresis).
These two sequences are canonically equivalent in Unicode and
represent distinct string values in Shakva.

## Tuples

A *tuple* is a composite value with a finite, ordered sequence of
components. Two tuples are identical if and only if they have the
same number of components and the same value at each position.

A *tuple type* is the Cartesian product of its component types
restricted to combinations whose values can all exist in a common
[phase](basic-concepts.md#compile-time-and-runtime). A tuple can
exist in a given phase if and only if all its components can exist
in that phase.

A tuple belongs to a tuple type if and only if it has exactly as many
components as the type specifies and each component belongs to the
type at its position.

For example, the four pairs in (`bool`, `bool`) are `(true, true)`,
`(true, false)`, `(false, true)` and `(false, false)`.

The product of zero types contains only the empty tuple `()` and is
therefore identical to the [unit type](basic-concepts.md#types).
If any component type is empty, the tuple type is empty.

A tuple type can also be empty when all its component types are
nonempty. Suppose `r` is a [reference](basic-concepts.md#references)
to a runtime identity. The type `int` can exist only at compile time
and `r` only at runtime. No phase admits the pair `(int, r)`, so
({int}, {*r*}) is identical to ⊥.

The restriction applies to each combination of values. For example,
({int} ∪ {42}, {*r*}) contains exactly one pair, `(42, r)`.

Tuple types are covariant in each component. Replacing a component
type with a supertype produces a supertype of the original tuple type.

Tuple types distribute over unions in each position. For example,
(*A* ∪ *B*, *C*) is identical to (*A*, *C*) ∪ (*B*, *C*).
