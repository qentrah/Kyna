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
