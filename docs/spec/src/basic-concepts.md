# Basic concepts

## Values

A *value* is the result of a computation.
Values are immutable.

Let \\(\mathcal{V}\\) denote the set of all values.

## Types

A *type* is a set of values. For every type \\(T\\), \\(T \subseteq \mathcal{V}\\).

A value \\(v\\) *belongs to* a type \\(T\\) if \\(v \in T\\).
A value may belong to more than one type.

## Expressions and evaluation

An *expression* describes a computation.

*Evaluation* is the process of performing the computation described by an expression.

If evaluation completes normally, it produces a value.
Evaluation can also transfer control elsewhere or continue indefinitely.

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
