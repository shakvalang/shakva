# Basic concepts

## Values

A *value* is the result of a computation.

Values are immutable.

## Types

A *type* is a set of possible values. A value may belong to more than
one type.

A type *A* is a *subtype* of a type *B* if every value of *A* is also
a value of *B*. In this case, *B* is a *supertype* of *A*.

The *union* of two types contains exactly the values that belong to
either type or both.

## Expressions and evaluation

An *expression* describes a computation.

*Evaluation* is the process of carrying out the computation described
by an expression.

If evaluation completes normally, it produces a value.

A *side effect* of a function call is an observable change to the
state of the program or its environment beyond the function's
explicit outputs.

## Variables

A *variable* holds a value that may change over time.

Each variable has a distinct *identity* that remains unchanged
throughout its lifetime.

Different variables may hold the same value.

*Initialization* gives a variable its initial value.

An *assignment* replaces the current value of a variable with a new value.

## Copying, moving, borrowing and references

A *copy* operation creates an independent copy of a value.

A *move* transfers ownership of a value.

A *borrow* grants temporary access to a value without transferring
ownership.

A *reference* is a value that provides access to another value.

## Names and bindings

TBD

## Scopes

TBD

## Declarations

TBD

## Constants

TBD

## Functions

TBD

## Static typing

Shakva is *statically typed*. The compiler checks at compile time
whether each operation is valid for the types of its operands.

The type of an expression describes the values to which it may evaluate.

## Structural typing

Shakva is *structurally typed*. The structure of types determines their
compatibility, regardless of the names used to refer to them.

## Flow-sensitive typing

The *storage type* of a variable is the set of values it may hold.
It remains fixed throughout the lifetime of the variable.

The *flow type* of a variable at a particular point in a program
describes the values the variable may hold there, taking into account
the control flow leading to that point. It is always a subtype of the
variable's storage type.

For example, suppose a variable can hold an integer or a string.
In a branch where a test has established that the variable holds an
integer, it can be used as an integer. Its storage type still permits
both integers and strings.

## Type inference

Shakva supports *type inference*. The compiler can infer constraints
on the types of function parameters from the operations in the function
body.

For example, if a function returns the sum of its two parameters,
addition must be defined for that pair of types. The compiler can
infer the function's return type from the result type of addition.

## Compile time and runtime

TBD
