# Basic concepts

## Values

A *value* is the result of a computation.

Values are immutable.

## Types

A *type* is a compile-time-only value that describes a set of
possible values.

A value *belongs to* a type if it is an element of the set described
by that type. A value may belong to more than one type.

Two types are *identical* if and only if they describe the same set
of values.

A type *A* is a *subtype* of a type *B* if every value that belongs
to *A* also belongs to *B*. In this case, *B* is a *supertype* of *A*.

The *union* of two types describes the set of values that belong to
either type or both.

The *empty type* is the type to which no value belongs. It is a
subtype of every type. The union of any type *T* with the empty
type is identical to *T*.

The *unit value* is the empty tuple, written `()`. The *unit type*
is the type whose only value is `()`.

## Expressions and evaluation

An *expression* describes a computation.

*Evaluation* is the process of carrying out the computation described
by an expression.

If evaluation completes normally, it produces a value.

A *side effect* of a function call is an observable change to the
state of the program or its environment beyond the function's
explicit outputs.

## Static and dynamic properties

A *static property* describes a program independently of any
particular evaluation.

A *dynamic property* describes a particular evaluation.

For example, the number of parameters of a function is a static
property. The value a parameter receives in a particular call is
a dynamic property of that call.

A branch is *statically unreachable* if the language's rules for
control flow establish that evaluation cannot enter it. All other
branches are considered reachable. Optimizations cannot change
this classification.

## Compile time and runtime

Shakva distinguishes two semantic phases. *Compile time* covers
checking the program and performing the computations required by
the language to prepare it for execution. *Runtime* covers the
execution of the program.

Evaluation can take place in either phase. For example, the value
a parameter receives in a call is a dynamic property even when the
call takes place at compile time.

The language rules determine the phase of each evaluation. An
implementation may choose when to perform the computation as long
as it preserves the specified behavior. For example, suppose
`2 + 3` is evaluated at runtime. An implementation may compute the
sum in advance without changing the phase of the evaluation.

A *compile-time-only value* can exist only at compile time.
This is a property of the value itself, independent of the static
type of the expression that yields it.

Suppose the static type of an expression permits both integers and
types. If evaluating the expression at compile time yields `42`,
that integer can be used at runtime. If it yields a type, that
result is compile-time-only.

A *composite value* is made up of other values called its *components*.
If any component is a compile-time-only value, the entire composite
value is compile-time-only. This rule applies recursively.

For example, suppose `T` is a type. The pair `(42, T)` can exist
only at compile time because one of its components is a type.
Extracting `42` from the pair at compile time yields an integer
that can be used at runtime.

## Identity and state

An *identity* is an entity in the semantic model that serves as a key
in the program's state. Identities and values are disjoint categories.
Each new identity is distinct from all previously created identities.

The *state* of a program associates identities with values.
Different identities may be associated with the same value.

Compile-time and runtime evaluations have separate states. Each
identity belongs to exactly one phase, the phase in which it is
created. Only evaluations in that phase can read or change the value
associated with the identity.

*Initialization* establishes an association between an identity and
its initial value.

An *assignment* replaces the value associated with an identity.

## Copying, moving, borrowing and references

A *copy* operation creates an independent copy of a value.

A *move* transfers ownership of a value.

A *borrow* grants temporary access to a value without transferring
ownership.

A *reference* is a value that refers to a particular identity and
provides access to the value currently associated with it. The
reference continues to refer to the same identity across assignments.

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
evaluation.

## Scopes

A *scope* is a region of a program in which names can be introduced.

Scopes can be nested. A scope that immediately encloses another scope
is its *parent scope*.

A binding site is *visible* at a point in a program if the name it
introduces can be used there to refer to that site.

A binding site *shadows* another site that introduces the same name
if it prevents the other site from being visible.

*Name resolution* determines which binding site a use of a name
refers to.

Shakva uses *lexical scoping*. The visibility of a binding site is
determined by the lexical structure of the program.

Every use of a name must resolve to a visible binding site, even
in a statically unreachable branch. An unresolved name is a
compile-time error.

Each evaluation of a name uses a particular binding from the
resolved site. If the binding is direct, evaluation yields the bound
value. If the binding uses an identity, evaluation yields the value
currently associated with that identity.

For example, a function parameter introduces a name at one binding
site. A use of that parameter in the function body always resolves
to the same site. Each call creates its own binding for the parameter.

## Constants

A *constant* is a name bound directly to a value. A constant has no
identity of its own, so a reference cannot target the constant itself.
Assignment to a constant is invalid.
Every evaluation of the name through the same binding yields the
same value.

The value of a constant may be computed at compile time or at runtime.

For example, suppose a function binds a local constant `square` to
the square of its argument. A call with `3` binds `square` to `9`.
A call with `4` creates a separate binding for `square` with the
value `16`.

The binding site of a constant is visible within its own definition
unless shadowed. The constant's value becomes *available* once the
binding has been established.

The compiler must verify that a constant's value will be available
whenever its name is evaluated. This check ignores uses in statically
unreachable branches. Failure to establish availability is a
compile-time error.

For example, defining `x` as `x + 1` is invalid because computing
the sum requires the value of `x` before it is available. The same
error occurs if the definition immediately calls a function that
returns `x + 1`.

When `x` is defined as `if true { 42 } else { x }`, the use of `x`
in the `else` branch resolves to the constant being defined. The
availability check ignores this use because the branch is statically
unreachable. If the condition can be false, the check fails.

In `if true { 42 } else { unknown }`, name resolution fails if
no binding site for `unknown` is visible in the `else` branch.

A constant `f` can denote a function that calls `f` recursively.
Creating the function leaves its body unevaluated. By the time
the recursive call reads `f`, the binding has been established.

## Variables

A *variable* is a name bound to an identity. Assignment to a variable
replaces the value associated with that identity. The binding remains
unchanged.

Variables can be initialized, read and assigned to at compile time
or at runtime.

For example, suppose a function initializes a local variable `count`
to `0` and binds a constant `initial` to the current value of `count`.
After the function assigns `1` to `count`, evaluating `count` yields
`1` and evaluating `initial` still yields `0`. The same rules apply
in either phase.

Suppose a constant `r` holds a reference to `count`. Evaluating `r`
yields the same reference throughout the binding's lifetime. Reading
through that reference yields the current value of `count`.

If the call takes place at compile time, the reference held by `r`
is a compile-time-only value. The pair `(initial, r)` is therefore
also compile-time-only. The integer value of `initial` can still
be used at runtime.

## Functions

A *function* is a value that describes a computation with zero or
more *parameters*. A *call* supplies *arguments* for the parameters
and performs the computation. If the call completes normally, it
returns a value.

All functions, including named functions, are *first-class values*.
A function can be bound to a name, passed as an argument, returned
from a call or stored in a composite value. Functions can be created
at compile time or at runtime.

A named function definition introduces the function's name as a
constant bound directly to the function value.

For example, suppose `square` is a named function that returns the
square of its argument. Assigning another function to `square` is
invalid because `square` is a constant.

Now suppose `apply` takes two parameters, `f` and `x`, and returns
the result of calling `f` with `x`. The call `apply(square, 3)`
passes `square` as the first argument and returns `9`.

## Static typing

Shakva is *statically typed*. The compiler checks at compile time
whether each operation is valid for the types of its operands.
Every branch must be well-typed, including statically unreachable
branches.

For example, suppose `square` accepts only integers. The expression
`if true { 42 } else { square('hello') }` is a compile-time error
because the argument to `square` is a string.

The type of an expression describes the values it may produce on
normal completion. If the language's control flow rules establish
that an expression cannot complete normally, it has the empty type.
If an expression of the unit type completes normally, it yields `()`.

The inferred type of a conditional expression is the union of the
result types of its reachable branches.

For example, both branches of `if true { 42 } else { 'hello' }` are
well-typed. The `else` branch is statically unreachable, so the
expression has the same inferred type as `42`.

Now suppose both branches of `if condition { 42 } else { return 0 }`
are reachable. The expression `return 0` returns `0` from the enclosing
function and has the empty type. It contributes no values to the
result of the conditional, so the conditional again has the same
inferred type as `42`.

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

A nominal tag is part of a value's structure. It cannot be ignored
when determining whether the value belongs to a structural type.

For example, let `Pair` be the structural type of pairs of integers.
Suppose `Point` and `Size` are separately defined nominal types, both
represented by `Pair`. The three types are pairwise disjoint. The
pair (3, 4), the point it represents and the size it represents are
three distinct values.

If the representation has no values, the nominal type has no values
either. All such types describe the empty set and are therefore
identical to the empty type.

## Flow-sensitive typing

The *storage type* of an identity describes the set of values that
may be associated with it. It remains fixed even as the associated
value changes.

The *flow type* of an identity at a particular point in a program
describes the values that may be associated with it there, taking
into account the control flow leading to that point. It is always
a subtype of the storage type.

For example, suppose the storage type of an identity permits both
integers and strings. In a branch where a test has established that
the current value is an integer, the program can use it as an integer.
The storage type still permits both integers and strings.

## Type inference

Shakva supports *type inference*. The compiler can infer constraints
on the types of function parameters from the operations in the function
body.

For example, if a function returns the sum of its two parameters,
addition must be defined for that pair of types. The compiler can
infer the function's return type from the result type of addition.
