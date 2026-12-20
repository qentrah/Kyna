# Type system

The Rust frontend interns function signatures, list element types, and unions so bindings can refer to them by ID. Compatibility is directional. Both `int` and `float` fit `num`, a value fits a union if it fits one arm, and `null` fits nullable types. Use `any` when a value needs runtime checking.

A nullable scalar such as `int?` accepts its scalar type or `null`. A `num?` accepts integers, floating-point values, and `null`. Kyna checks an `any` value when it enters a `num` or nullable binding, return, or function parameter. Typed indexing also checks numeric and nullable elements, including elements written through untyped aliases. Incompatible values report `KRT2200`.

An `array<T>` carries its element type through indexed reads and writes. The compiler can store a local numeric array directly in native memory when no alias or heap observation requires a shared Kyna array.

Binding mutability is independent of type. The analyzer records `var`/`const` mutability and rejects assignments to `const`, while runtime cells repeat the check as a safety boundary. Members are similarly separate from bindings, allowing a mutable field through an immutable object reference.

Function parameter types and explicit return contracts are checked. An omitted return annotation is inferred from checked return statements; recursive inference requires an explicit return annotation. Explicit annotations remain strict. `void` and `null` are distinct.

## Interfaces

Interfaces (`intf`) are structural contracts checked at `implements` conformance and object-literal assignment:

```kyna
intf Shape {
  area(): float;
}
intf Named<T> extends Shape {
  name: str;
  label?: T;
}
class Circle implements Named<str> {
  public name: str = "circle";
  public fn area(): float { return 3.14; }
}
```

- Each parent in `extends` must name a declared interface. Inheritance can repeat an identical member through multiple parents. Conflicting inherited signatures and redeclarations in the child are errors.
- Generic interface parameters (`intf Named<T>`) are instantiated at `implements`/`extends` sites, with type substitution applied to inherited fields, methods, call signatures, and index signatures.
- Optional properties (`name?: T`) are not required of implementing classes or object literals.
- Both `implements` and assignment to an interface require public instance members. Private, protected and static fields cannot supply an instance contract. Method parameters and results are checked after generic substitution.
- An initialized class field retains its declared type on reads. Fields without an initializer can still hold `null` before assignment, so nullable reads preserve that value. A non-null destination checks the field declaration at compile time and the value at runtime. Assignments always check the declared type.
- For nested object literals, `KSEM1506` identifies the failing field path. For example, assigning `{body: {status: 42}}` where `status` must be a string reports `in field 'body', field 'status' expected str, found int`.

An index signature checks the values of a closed object. It does not add new keys at runtime. The key type is `str`. Missing keys report `KRT2105`.

```kyna
intf Counts { [key: str]: int; }
const counts: Counts = {ready: 2, waiting: 1};
counts["ready"] = counts["ready"] + 1;
print(counts["ready"]);
```

Classes expose named members. They cannot implement callable or indexed interfaces. Use a typed function for a callback or an object literal for a collection of string keys.

Type-definition files (`.kyna.d`, `.d.ky`, `.ky.d`) are ambient: they declare interfaces used only at compile time and never execute.

## Aliases and function values

`type Count = int;` names an existing type. Export aliases and structural
interfaces from ordinary source files and use `import type` to keep the import
out of runtime initialization. `any` remains an explicit escape hatch; imports
do not silently erase checked signatures. Exported interface contracts resolve
private aliases and retain private interface dependencies without making those
names importable. Generic arguments preserve nullability and nested types;
object literals are checked recursively against nested interface fields.

Function values can be annotated as `fn(int, str): bool`. Their argument and
return contracts remain checked when assigned to bindings or imported. An
unannotated recursive function requires an explicit return annotation to break
the inference cycle. Alias cycles and invalid generic arity are diagnosed.

## Typed callbacks

Use `fn` or its alias `func` for a named function. A block arrow is a function
value with typed parameters. Give a result type when returning a value. An
omitted arrow result defaults to `void`.

```kyna
type Transform = fn(int): int;

fn offset(n: int): Transform {
    return (x: int): int => { return n + x; };
}

const addTwo = offset(2);
const show = (n: int) => { print(n); };
show(addTwo(40));
```

The same lexical capture rules apply to arrows and nested named functions.
Extracting a bound method such as `const transform = instance.apply;` preserves
its parameter and return types. A bare `func` annotation accepts a callable
without specifying its signature. Prefer a typed contract for callbacks.
Aliases, classes and interfaces share the type namespace.

## Assignment boundaries

- [Union bindings, arguments and returns (#129)](https://github.com/qentrah/Kyna/issues/129)
  check dynamic inputs against their alternatives. A string entering
  `int | bool` raises `KRT2200`. When runtime tags cannot establish a contract
  such as a typed callback signature, the checker rejects the dynamic conversion.
- [Writable interfaces (#130)](https://github.com/qentrah/Kyna/issues/130)
  preserve the types of existing fields. A fresh object literal can initialize
  a `num` field with an integer. An existing object with an inferred `int`
  field cannot expose that field as writable `num` through a second reference.
- [Nullable scalars (#131)](https://github.com/qentrah/Kyna/issues/131)
  accept either spelling, including `int?`, `int | null` and `null | int`.
  An `int?` or `float?` can widen to `num?`. A nullable source still requires
  a null check before use as a non-null scalar.
- A void expression cannot initialize a variable or constant.

## Generic declarations

A top-level function such as `fn first<T>(xs: array<T>): T { return xs[0]; }`
infers its type arguments from the argument types. Repeated
uses of the same parameter require the same type. Write an explicit result
type. A bound such as `T: num` limits the accepted arguments. Generic functions
require direct calls. Use a typed wrapper to pass one as a callback.

Use `class Box<T>` and `new Box<int>(42)` to specialize instance fields,
constructors and methods. Provide explicit class type arguments. Generic
classes currently support instance members and cannot serve as base classes.
The compiler shares the boxed implementation between specializations.
Generic aliases such as `type Grid<T> = array<array<T>>;` can be used in
signatures. The checker substitutes parameters in nested arrays, callbacks,
futures, unions, generic classes and interfaces. It checks the resulting
signature at the call site. For example, when passed a `Grid<int>`,
`fn cell<T>(g: Grid<T>): T { return g[0][0]; }` returns an `int`.

## Tagged results and deferred calls

[The typed results example](../examples/language/typed_results.kyna) combines
these features in Kyna. Run `ky examples/language/typed_results.kyna`.
The expected output is `42` followed by `KRT2204`. No external library is
needed. The Rust frontend checks the program and lowers enum construction
and matching to objects and branches. The native runtime and interactive
evaluator share the future and width checks.

Declare closed variants with `enum Reading { Sample(int), Missing }`.
Construct each variant with parentheses, including `Reading.Missing()`.
Match arms bind payloads only within the selected arm. Cover every variant
or finish with `_`. Duplicate or unreachable arms are errors. Declare an
enum before signatures using it. Patterns currently unpack one level.

A top-level `async fn read(): int` returns `Future<int>` to its caller.
Calling it evaluates the arguments immediately. The body starts on first
await or when the session dispatches the scheduled future. Later awaits
reuse its result or rethrow its error. A self-await raises `KRT2302`.
Ordinary calls stay synchronous and awaiting an ordinary value returns it.

The scheduler runs cooperatively on the session thread. `schedule(f)`
enqueues a pending future once and returns the same future. `runNext()`
dispatches one ready task, in queue order, and returns false for an empty
queue. `runTasks()` drains the queue. Awaiting a queued future drives the
queue until that future finishes. A failed scheduled task keeps its error
for the caller to catch on await.

`delay(ms)` creates a timer with a deadline measured from creation. Other
ready tasks run while the timer waits. When only timers remain, the scheduler
waits for the nearest deadline. `cancel(f)` returns true if it cancelled
a pending, queued or running future. Repeated cancellation and cancellation
after completion return false. Awaiting a cancelled future raises `KRT2303`.

A running future checks cancellation on scheduler returns, at loop
checkpoints and before publishing its result. Every 256 loop iterations,
it offers another ready task a turn. Call `yieldTask()` to do so sooner
without waiting for an unexpired timer. Nested dispatch uses the session
stack, so automatic yields are bounded. A blocking host call must return
before the session can process a cancellation.

Native programs and the REPL can schedule `readFileAsync(path)`,
`writeFileAsync(path, text)` and `fetchAsync(url, options?)`. The first
schedule or await submits work to a pool of four workers. Only owned data
crosses threads. A full or unavailable queue raises `KRT2304` on await.
Cancellation discards the result. A submitted write or HTTP request can
still take effect. Existing synchronous calls continue to block.

```kyna
const a = schedule(readFileAsync("a.txt"));
const b = schedule(readFileAsync("b.txt"));
print(await a, await b);
```

```kyna
async fn double(n: int): int { return n * 2; }
const timer = schedule(delay(1000));
const job = schedule(double(21));
print(await job);
print(cancel(timer));
```
