# Type system

## Implemented source types

Save the examples in order to a `.kyna` file for `ky check` and `ky run`, or
enter them in order in `ky repl`. For interfaces and aliases, the examples
exercise a value through the declared contract. The REPL examples use local
declarations.

| Family | Source spelling and example | Check | Native | REPL |
| --- | --- | --- | --- | --- |
| Signed 64-bit integer | `const count: int = 2147483648; print(count);` | Yes | Yes | Yes |
| 64-bit floating point | `const ratio: float = 1.5; print(ratio);` | Yes | Yes | Yes |
| Numeric supertype | `amount: num = 1; amount = 2.5; print(amount);` | Yes | Yes | Yes |
| Boolean | `const enabled: bool = true; print(enabled);` | Yes | Yes | Yes |
| Text | `const title: str = "Kyna"; const caption: string = title; print(caption);` | Yes | Yes | Yes |
| Unicode scalar | `const letter: char = 'é'; print(letter);` | Yes | Yes | Yes |
| Null | `const missing: null = null; print(missing);` | Yes | Yes | Yes |
| No function result | `fn announce(): void { print("ready"); } announce();` | Yes | Yes | Yes |
| Dynamic values | `current: any = 1; current = "ready"; print(current);` | Yes | Yes | Yes |
| Dynamic arrays | `const scores: array<int> = [3, 5]; const mixed: array = [3, "five"]; print(scores[1], len(mixed));` | Yes | Yes | Yes |
| Array slicing | `const first = scores.slice(0, 1); print(first[0]);` | Yes | Yes | Yes |
| Plain objects and inferred shapes | `const item: object = { name: "Notebook" }; print(item.name);` | Yes | Yes | Yes |
| Classes | `class Item { public name: str; public init(name: str) { self.name = name; } } const notebook: Item = new Item("Notebook"); print(notebook.name);` | Yes | Yes | Yes |
| Structural interfaces | `intf Named { name: str; } const named: Named = { name: "Notebook" }; print(named.name);` | Yes | Yes | Yes |
| Function values | `fn twice(n: int): int { return n * 2; } const double: fn(int): int = twice; print(double(3));` | Yes | Yes | Yes |
| Type aliases | `type Count = int; const total: Count = 4; print(total);` | Yes | Yes | Yes |
| Unions | `var identifier: int \| str = 1; identifier = "one"; print(identifier);` | Yes | Yes | Yes |
| Nullability | `var label: str? = null; label = "ready"; print(label);` | Yes | Yes | Yes |
| Generic interfaces | `intf Box<T> { value: T; } const boxed: Box<int> = { value: 6 }; print(boxed.value);` | Yes | Yes | Yes |

`.slice(start, end)` returns a new array with a shallow copy of the selected
elements. See the [arrays and rows guide](arrays.md) for nested rows and typed
indexing. Kyna can infer field shapes from literals such as
`const item = { name: "Notebook" };`. Class fields can also take their type from
an initializer such as `count = 0;`. See the
[field types and initialization guide](object-model.md#field-types-and-initialization).

## Library values

Library operations use the source types above. For example, `map([1, 2], twice)`
transforms an array with the `twice` function from the table, `unique([1, 1, 2])`
returns an array with duplicate elements removed, and `createQueue()` returns
an array that can be used with `enqueue` and `dequeue`. `readFile` returns `str`
and `writeFile` takes `str` content. An `array<int>` can hold byte values for a
protocol prototype, with range validation supplied by the program.

## Proposed and undecided families

These families have no current source spelling. The order below prioritizes
concrete use cases for future work.

| Priority | Family | Status | Use case |
| --- | --- | --- | --- |
| 1 | Explicit numeric widths and binary data | Proposed. See the [fixed-width numeric and bytes design](fixed-width-numerics.md) for the selected types, conversions, and runnable boundary examples. | Decode and write binary file headers with checked byte ranges and field widths. |
| 2 | Maps and sets | Proposed. See [typed collections](typed-collections.md#proposed-forms). | Count words by keys discovered at runtime and track distinct words. |
| 3 | Fixed arrays and a separate slice type | [Fixed arrays proposed](typed-collections.md#fixed-size-vector). A borrowed slice type is undecided. | Require exactly three coordinates in a geometry API and pass views over portions of large buffers. |
| 4 | Named data-only records and tuples | [Tuples proposed](typed-collections.md#two-value-return). A separate record declaration is undecided. Closed objects and structural interfaces are available today. | Declare reusable data layouts or return a parsed string and the next input offset as a fixed-length pair. |
| 5 | Generic functions, classes, aliases, and type constraints | Undecided. Generic interfaces and the built-in `array<T>` are supported. | Implement a reusable container or algorithm while preserving element types at call sites. |
| 6 | Explicit pointers and references | Undecided. Arrays and objects already have shared reference semantics. | Share or borrow host buffers in a native extension. |
| 7 | Channels | Undecided. | Send typed results between concurrent workers when a concurrency model is available. |

## Compatibility and inference

`int` and `float` both fit `num`. A value fits a union if it fits one arm.
Types are non-nullable by default, and `T?` accepts `T` or `null`. `any` is
an explicit escape hatch from static compatibility. Unrelated inferred types
do not widen to `any`. See the [inference discussion (#20)](https://github.com/qentrah/Kyna/issues/20).

A nullable scalar such as `int?` accepts its scalar type or `null`. A `num?` accepts integers, floating-point values, and `null`. Kyna checks an `any` value when it enters a `num` or nullable binding, return, or function parameter. Typed indexing also checks numeric and nullable elements, including elements written through untyped aliases. Incompatible values report `KRT2200`.

First assignment and `var` introduce mutable bindings with fixed types.
The analyzer rejects reassignment of `const` bindings. Object fields have
their own mutability, so a mutable field can be assigned through an immutable
object reference.

Function parameter types and explicit return contracts are checked. An omitted return annotation is inferred from checked return statements; recursive inference requires an explicit return annotation. Explicit annotations remain strict. `void` and `null` are distinct.

## Interfaces

Interfaces (`intf`) are structural contracts checked at `implements` conformance and object-literal assignment:

```kyna
intf Shape {
  area(): float;
}
intf Named<T> extends Shape {
  name: str;
  label?: str;
  (): int;                 // call signature
  [key: str]: int;         // index signature
}
class Circle implements Named<float> {
  public name: str;
  public fn area(): float { return 3.14; }
  public fn _(): int { return 1; }
}
```

- Declare each field or method name once. A missing parent is an error. Two parents can share a field type or an identical method signature. A field required by either parent stays required. Conflicting member names or types report `KSEM1509`. See [#88](https://github.com/qentrah/Kyna/issues/88).
- `extends` merges parent contracts (a base's members are inherited); a generic parent can be specialized, e.g. `extends Base<int>` binds the parent's type parameter.
- Generic interface parameters (`intf Named<T>`) are instantiated at `implements`/`extends` sites, with type substitution applied to inherited fields, methods, call signatures, and index signatures.
- [Optional properties](https://github.com/qentrah/Kyna/issues/103) such as `group?: int` may be omitted. Reading an omitted property through the interface returns `null` and leaves the object's keys unchanged. A supplied value must still be an `int`. Use `group?: int?` to also accept explicit `null`. Closed objects only allow writes to existing keys, so initialize the field if you intend to update it.
- An optional scalar read has type `T?`. Store the result in a local and check it against `null` before using it as `T`. For example, `var g = p.group; if (g == null) { return 0; } return g;` handles older callers that omit the field. Reassignment and loop entry clear the compiler's assumption that the local is present. Checks on repeated field accesses do not narrow the field.
- `implements` requires compatible public fields and methods; method parameter and return types are checked after generic substitution.

[Fresh array literals](https://github.com/qentrah/Kyna/issues/104) inside an interface literal use the declared field type. This also works inside nested object and array literals.

```kyna
intf Filter { include: array<int>; group?: int; }
const filter: Filter = {include: []};
push(filter.include, 7);
```

An existing array keeps its element type. If you create the array before building the filter, declare it as `const ids: array<int> = [];` and pass `{include: ids}`.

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

## Checked lookups and collection results

An [index signature](https://github.com/qentrah/Kyna/issues/122) checks the
values in an object literal and the values read or written through string keys.
A literal key such as `row["count"]` also uses the type of a declared field.
Use an existing key when writing to a closed object.

```kyna
intf Counts { [key: str]: int; }
const counts: Counts = {ready: 2};
counts["ready"] = counts["ready"] + 1;
print(counts["ready"]);
```

This prints `3`. Assigning a string to the same key fails during checking.

[Predicate callbacks](https://github.com/qentrah/Kyna/issues/124) for
`find`, `any` and `all` take an element and optionally its integer index.
They return a boolean. [Removing duplicates](https://github.com/qentrah/Kyna/issues/126)
with `unique` preserves the array element type. On an array of integers,
`find`, [`pop`, `dequeue` and `peekQueue`](https://github.com/qentrah/Kyna/issues/125)
return `int?`. A missing match or empty input produces `null`.

```kyna
fn even(n: int): bool { return n % 2 == 0; }
const ids: array<int> = unique([1, 1, 2]);
const hit: int? = find(ids, even);
print(hit, len(ids));
```

This prints `2 2`. Check a nullable local again after a call if a
[closure can change it](https://github.com/qentrah/Kyna/issues/123).
A guard on an unrelated local remains valid.

In [the REPL](https://github.com/qentrah/Kyna/issues/127), if an initializer
throws, enter the corrected declaration again with the same name. Earlier
completed statements keep their effects. Resubmit any statements that followed
the failed initializer.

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
