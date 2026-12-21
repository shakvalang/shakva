# Designing Sylva

Sylva will execute bytecode produced by the Shakva compiler. The first
[bootstrap check](bootstrap.md) for Sylva is to run a small program twice.
Write its bytecode by hand, then generate it with a compiler written in
Shakva and built by stage0. Check both runs against the same expected output.

Start with an interpreter in Rust. Revisit implementing Sylva in Shakva
if the language gains the low-level facilities the VM needs. The compiler
can rebuild itself on a VM that stays in Rust.

## How to work through a design choice

1. Pick a small Shakva program that needs the feature. Predict its behavior
   from the [language semantics](semantics.md).
2. Trace the program by hand. Show what each instruction reads and writes,
   how memory changes and which instruction runs next.
3. Compare alternatives on the same example. Discuss what each costs the
   compiler, the interpreter and the person debugging the program.
4. Record each agreed architectural choice in the [ADR registry](adr/README.md).
5. Implement a small step and check the observable behavior with a test.
   Use the [CLI suite](../tests/README.md) for compiler behavior.

The topics below give a discussion order. Build the first working interpreter
as soon as the example has enough instructions to run. Return to the other
questions as the compiler needs more of Shakva.

## Topics and checks

1. **Execution model.** Trace `next := a + b` with `a = 2` and `b = 3`.
   Compare an operand stack, numbered virtual registers and a mixed
   instruction that reads one operand from the stack and one from a local.
   Track the program counter and locate the result after each step.
2. **Functions.** Draw the call frames for the example below. Locate
   arguments, locals, return addresses and results. Repeat with recursion
   to check that two calls to the same function have independent locals.
3. **Control flow.** Trace [iterative Fibonacci](../examples/fibonacci.shk)
   through a loop iteration and the final failed condition. Identify the
   targets of conditional jumps, `break` and `continue`.
4. **Value representation.** Sketch how a slot can hold an `int`, `bool`,
   `str`, `unit` or a composite value. Show how adding one to
   `9223372036854775807` preserves [integer precision](semantics.md#integers).
5. **Memory management.** Follow a list allocated in a function and returned
   to its caller. Identify what keeps it alive and when its storage can be
   reclaimed. Compare ownership, reference counting and tracing collection.
6. **Shakva semantics.** Copy a record containing a list and append to the
   copy. Check that the original stays unchanged. Repeat through an
   [`inout` parameter](semantics.md#parameters-and-arguments) and show why
   the caller now sees the change.
7. **Instruction set.** Specify the operands, effects and failure cases of
   each instruction needed for the first program. Compare typed and generic
   operations. Write the program by hand and check the trace.
8. **Bytecode format.** Encode and decode the hand-written instructions.
   Decide how to refer to constants and functions, how to group them in
   modules and how to identify incompatible formats.
9. **Interpreter.** Run the hand-written program in Rust and compare the
   result with the prediction. Check that malformed bytecode produces a
   diagnostic, for example when an instruction lacks an operand.
10. **Bytecode generator.** Start from the tree returned by
    [`parseFile`](../shkc/parse.shk). Resolve names, check types and emit
    instructions in Shakva. Run the generated program on Sylva and check
    the same output as in step 9.
11. **Self-hosting.** Extend the compiler and VM until the compiler can
    compile its own sources to bytecode. Run that compiler on Sylva, rebuild
    it and run the same tests on both builds. Compare the bytecode too if
    generation is deterministic.

## Call frames for the next discussion

The choice between stack, register and mixed instructions is open. An
operand stack holds intermediate values. A call stack keeps track of
active calls. A register machine can use a call stack with a separate
range of virtual registers for each call.

Use this example to explore that arrangement before choosing an execution model.

```shakva
fn double(x: int) -> int {
    x + x
}

fn calculate(x: int) -> int {
    double(x) + 1
}

println(calculate(5))
```

Pause inside `double`. Draw the two bindings named `x` as indices in a Rust
array. Where does the VM remember that `calculate` still has to add one?
Follow the return value `10` back to the caller, identify which slots can
be reused and check that the program prints `11` followed by a newline.
