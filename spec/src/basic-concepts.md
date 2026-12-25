# Basic concepts

## Values

A *value* is the result of a computation.

Values are immutable.

A *composite value* is made up of other values called its *components*.
For example, the components of the pair `(3, 4)` are `3` and `4`.

## Types

A *type* is a set of values. A value *belongs to* a type if it is
an element of that set. A value may belong to more than one type.

Two types are *identical* if and only if they contain the same values.
The way a type is constructed does not affect its identity.

A type *A* is a *subtype* of a type *B* if every value that belongs
to *A* also belongs to *B*. In this case, *B* is a *supertype* of *A*.

The *union* of two types contains exactly the values that belong
to either type or both.

The *empty type* is the type to which no value belongs. It is a
subtype of every type. The union of any type *T* with the empty
type is identical to *T*.

The *unit value* is the empty tuple, written `()`. The *unit type*
is the type whose only value is `()`.

## Type values

A *type value* is a [compile-time-only value](#compile-time-and-runtime)
that represents a type. Two type values are identical if and only if
they represent the same type.

A type need not have a corresponding type value. The rules for
membership and subtyping apply to all types, whether or not a program
can work with them as values.

At compile time, a program can bind a type value to a name, pass it
to a function, return it from a call or store it in a composite value.

## Expressions and evaluation

An *expression* describes a computation.

*Evaluation* is the process of carrying out the computation described
by an expression.

If evaluation completes normally, it produces a value. Evaluation
can also transfer control elsewhere or continue indefinitely.

A *side effect* is an observable change to the state of the program
or its environment caused by evaluation. For example, an expression
can write to a file and produce a value.

## Static and dynamic properties

A *static property* describes a program independently of any
particular evaluation.

A *dynamic property* describes a particular evaluation.

For example, the number of parameters declared by a function
definition is a static property. The value a parameter receives in
a particular call is a dynamic property of that call, even at
compile time.

## Compile time and runtime

Shakva distinguishes two semantic phases. *Compile time* covers
checking the program and performing the computations required by
the language to prepare it for execution. *Runtime* covers the
execution of the program.

By default, an expression is evaluated in the phase of its
enclosing context. In a runtime context, the expression is
evaluated at compile time if and only if the program explicitly
requires it or the language rules require it.

Knowing the argument of a call at compile time does not by itself
determine the phase of the call. Suppose `calculate` increments
a runtime counter. Each time execution reaches `calculate(42)`
in a runtime context, the call increments the counter at runtime.
Explicitly requiring this call to run at compile time is an error
because the [counter's identity](#identity-and-state) belongs
to runtime.

An implementation may choose when to perform a computation as
long as it preserves the specified behavior. For example,
precomputing the sum `2 + 3` leaves the phase of the evaluation
unchanged.

Every value can exist in at least one of the two phases.

A *compile-time-only value* can exist only at compile time.
This is a property of the value itself, independent of the static
type of the expression that yields it.

Suppose the static type of an expression permits both integers and
type values. If evaluating the expression at compile time yields
`42`, that integer can be used at runtime. If it yields a type value,
the result is compile-time-only.

A composite value can exist in a phase only if all its components
can exist in that phase. This rule applies recursively.

For example, suppose `t` is a type value. The pair `(42, t)` can exist
only at compile time because its second component is a type value.
Extracting `42` from the pair at compile time yields an integer
that can be used at runtime.

### Choosing a branch

An operation that requires a compile-time-only operand must be
evaluated at compile time. A value that can exist at runtime
imposes no such requirement on later uses, even if the program
computed it at compile time.

A conditional expression selects a branch in the phase of its
condition. The selected branch inherits the enclosing context
of the conditional expression.

For example, suppose a conditional expression occurs in a runtime
context. Let `T` and `str` be [type values](#type-values).

- If the condition directly compares `T` and `str` for equality,
  the comparison selects the branch at compile time.
- If a [constant](#constants) named `isString` holds the result
  of that comparison, using `isString` as the condition selects
  the branch at runtime by default. The constant holds a Boolean,
  which can exist in both phases.
- The same default applies when the condition is a Boolean
  [compile-time parameter](types.md#compile-time-and-runtime-parameters)
  named `debug`. Explicitly requiring compile-time evaluation of
  the condition selects the branch at compile time.

An implementation may eliminate a runtime branch whose outcome
it knows, but this optimization cannot change which programs
are valid.

## Identity and state

An *identity* is an entity in the semantic model that serves as a key
in the program's state. Identities and values are disjoint categories.
Each new identity is distinct from all previously created identities.

The *state* of a program associates each identity with at most one
value at a time. Different identities may be associated with the
same value.

Compile-time and runtime evaluations have separate states. Each
identity belongs to exactly one phase, the phase in which it is
created. Only evaluations in that phase can read or change the value
associated with the identity.

*Initialization* establishes an association between an identity and
its initial value.

An *assignment* replaces the value associated with an identity.

## References

A *reference* is a value with a *target identity* and a set of
*access permissions*. Every reference allows reading the value
currently associated with its target.

A reference is either *read-only* or *read-write*. A read-only
reference allows only reading. A read-write reference also allows
assignment to its target.

Two references are identical if and only if they have the same
target identity and the same permissions. Assignment changes
neither the target nor the permissions of a reference.

Converting a read-write reference to a read-only reference requires
an explicit operation. The result has the same target identity.
The original reference retains its permissions. A read-only
reference cannot be converted to a read-write reference.

A reference retains its permissions both when used as a value of
a [supertype](#types) and when shown to belong to a more specific
type.

For example, suppose `w` is a read-write reference to a variable
and `r` is the result of explicitly converting `w` to a read-only
reference. The two references are distinct values. After assigning
`42` through `w`, reading through `r` yields `42`. Assignment through
`r` is invalid. The program can still assign through `w`.

A reference's permissions apply only to access to its target
through that reference. Reading yields the stored value unchanged.
A reference read directly or as part of a composite value retains
its own permissions.

For example, suppose `slot` holds a read-write reference to a
variable `count`, and `s` is a read-only reference to `slot`.
Reading through `s` yields the read-write reference to `count`.
The program can assign `1` to `count` through that reference.
It cannot replace the reference in `slot` through `s`.

A reference can exist only in the phase to which its target identity
belongs.

## Names and bindings

A *name* is an identifier.

A *binding site* is a place in a program where a name is introduced.

A *binding* determines how a name denotes a value. It either binds
the name directly to a value or associates the name with an identity
through which the value is accessed. In either case, the association
remains fixed for the lifetime of the binding.

A single binding site can give rise to multiple bindings during
evaluation. The *lexical environment* of a particular evaluation
determines which binding it uses for each site.

## Scopes

A *scope* is a region of a program in which names can be introduced.

Scopes can be nested. A scope that immediately encloses another scope
is its *parent scope*.

A binding site is *visible* at a point in a program if the name it
introduces can be used there to refer to that site.

A binding site *shadows* another site that introduces the same name
if it prevents the other site from being visible.

*Name resolution* determines which visible binding site a use of
a name refers to.

Shakva uses *lexical scoping*. The visibility of a binding site is
determined by the lexical structure of the program.

To evaluate a name, look up its resolved site in the lexical
environment. A direct binding yields the bound value. A binding to
an identity yields the value currently associated with that identity.

For example, in a function that takes a parameter `x` and returns
`x`, the use of `x` always resolves to the same parameter site.
Each call creates its own binding for that site.

## Constants

A *constant* is a name bound directly to a value. A constant has no
identity of its own, so a reference cannot target the constant itself.
Assignment to a constant is invalid. Every evaluation of the name
through the same binding yields the same value.

The value of a constant may be computed at compile time or at runtime.

For example, two calls to the same function can bind a local
constant to different values. Each binding retains its own value.

## Variables

A *variable* is a name bound to an identity. Assignment to a variable
replaces the value associated with that identity. The binding remains
unchanged.

A variable can belong to either phase. Initialization, reads and
assignments all take place in the phase of its identity.

For example, suppose `count` is a variable initialized to `0` and
`initial` is a constant bound to its initial value. After assigning
`1` to `count`, reading `count` yields `1` and reading `initial` still
yields `0`.

A constant `r` can hold a reference to `count`. Reading through
`r` yields the current value of `count`. If the identity of `count`
belongs to compile time, both the reference and the pair
`(initial, r)` are compile-time-only values.

## Functions

A *function* is a value that describes a computation. A *call*
supplies exactly one value, the *argument*, and performs the
computation. If the call completes normally, it returns a value.

A single expression can describe more than one call. For example,
[specialization](types.md#compile-time-and-runtime-parameters)
produces a function that the same expression can then call with
a separate argument.

If evaluating `e` yields a value *v*, the argument in `f(e)` is
*v* itself. This holds regardless of how the function declares
its *parameters*. A parameter can receive the whole argument
or a component of it.

For example, suppose `draw` takes a pair of integers and binds
its components to the parameters `x` and `y`. If `p` holds
`(3, 4)`, then `draw(3, 4)`, `draw((3, 4))` and `draw(p)` all
supply the same pair. In each call, `x` receives `3` and `y`
receives `4`.

The argument in both `f()` and `f(())` is the [unit value](#types)
`()`.

Shakva has no variadic parameters. To accept tuples of
different lengths, a function can use a [list type](types.md#list-types)
or a [variadic tuple type](types.md#variadic-tuple-types) as its
argument type.

For example, suppose `sum` accepts exactly the lists of integers.
The calls `sum()`, `sum((42,))` and `sum(3, 4)` supply lists of
length zero, one and two, respectively. The call `sum(42)` is
invalid because its argument is the integer `42`.

All functions, including named functions, are *first-class values*.
A function can be bound to a name, passed as an argument, returned
from a call or stored in a composite value. Functions can be created
at compile time or at runtime.

### Function names

A named function definition introduces the function's name as a
constant bound directly to the function value.

For example, suppose the named function `square` returns the square
of its argument and `apply(f, x)` calls `f` with `x` and returns
the result. Then `apply(square, 3)` returns `9`. Assigning another
function to `square` is invalid because `square` is a constant.

Shakva does not overload function names. Each use of a function
name [resolves](#scopes) to a single binding site independently
of the argument type and the expected result type. If a call or
specialization is invalid, type checking reports an error without
trying another definition.

For example, suppose an inner function named `load` accepts only
strings and shadows an outer `load` that accepts integers. Where
the inner definition is visible, `load(42)` is invalid.

A single function value can have a
[polymorphic contract](types.md#polymorphic-contracts) or satisfy
an [intersection of function types](types.md#intersections-of-function-types).

## Static typing

Shakva is *statically typed*. Type checking determines at compile
time whether an operation is valid for the types of its operands.

If an expression has static type *T*, every value it produces on
normal completion belongs to *T*. The expression need not be able
to produce every value of *T*.

An expression of the empty type cannot complete normally because
there is no value it could produce. If an expression of the unit
type completes normally, it yields `()`. Having the unit type does
not guarantee termination.

## Structural and nominal types

A value belongs to a *structural type* if and only if it has the
structure the type specifies. For example, two independently defined
structural types that each describe exactly the pairs of integers
are identical.

Each *nominal type* definition introduces a unique *tag* and specifies
a *representation*, which is itself a type.

The values of a nominal type are exactly the values of its
representation tagged with that tag. Each nominal value is distinct
from the value that represents it. Different tags produce disjoint
sets of values.

The underlying value is a component of the nominal value. The tag
is part of the nominal value's structure. It cannot be ignored when
determining whether the value belongs to a structural type.

For example, let `Pair` be the structural type of pairs of integers.
Suppose `Point` and `Size` are separately defined nominal types, both
represented by `Pair`. The three types are pairwise disjoint. The
pair `(3, 4)`, the point it represents and the size it represents are
three distinct values.

If the representation has no values, the nominal type has no values
either. All such types describe the empty set and are therefore
identical to the empty type.

## Storage types and flow types

The *storage type* of an identity describes the set of values that
may be associated with it. It remains fixed even as the associated
value changes.

If a variable has declared type *T*, the storage type of its
identity contains exactly the values of *T* that can exist in
the [phase](#compile-time-and-runtime) of that identity.

The *flow type* of an identity at a particular point in a program
describes the values that may be associated with it there, taking
into account the control flow leading to that point. It is always
a subtype of the storage type.

For example, suppose the storage type of a variable's identity
permits integers and strings. At a point where its flow type permits
only integers, reading the variable yields an integer. Assigning a
string changes the value. The flow type immediately after that
assignment must include the string. The storage type stays the same.
