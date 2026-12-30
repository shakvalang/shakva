# Basic concepts

## Values

A *value* is the result of a computation. Values are immutable.

## Types

A *type* is a set of values.

A value \\(v\\) *belongs to* a type \\(T\\) if \\(v \in T\\).
A value may belong to more than one type.

## Locations and state

A *location* is an abstract storage cell. Locations and values are disjoint categories.

The *state* of a program associates each location with at most one value at a time.
Distinct locations may hold the same value.

*Initialization* establishes the initial value of a location.

*Assignment* replaces the value stored in a location. The identity of the location remains unchanged.

## References

A *reference* is a value that identifies a location, called its *target*.

Multiple references may have the same target.

Reading through a reference yields the value stored in its target.

## Names and bindings

A *name* is an identifier.

A *binding* associates a name with a value or a location.
This association remains fixed for the lifetime of the binding.

A *declaration* introduces zero or more names and establishes their bindings.

A *variable* is a name bound to a location.
Reading a variable yields the value stored in its location.
Assigning to a variable replaces that value.

## Expressions and evaluation

An *expression* describes a computation.

*Evaluation* is the process of performing the computation described by an expression.

If evaluation completes normally, it produces a value.
Evaluation can also transfer control elsewhere or continue indefinitely.

## Statements and execution

A *statement* describes an action.

*Execution* is the process of performing the action described by a statement.

An *expression statement* evaluates an expression and discards its resulting value.

## Side effects

A *side effect* is an observable change to the state of the program or its environment caused by evaluation.

For example, an expression can write to a file and produce a value.

## Static and dynamic properties

A *static property* is a property of a program or one of its parts that is independent of any particular evaluation.

A *dynamic property* is a property of a particular evaluation.

For example, the number of parameters of a function is a static property.
The value received by a parameter in a particular call is a dynamic property of that call.

## Compile time and runtime

Shakva distinguishes two semantic phases:

- *Compile time* is the phase in which the program is checked and computations required to prepare it for execution are performed.
- *Runtime* is the phase in which the program is executed.

Evaluation can take place in either phase.

A value may exist at compile time, at runtime, or in both phases.
