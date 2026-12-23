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
