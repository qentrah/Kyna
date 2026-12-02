# Type system

The analyzer uses a polymorphic type graph (`kyna::types::Type`, Universe singletons for primitives, signatures, named types, unions, and nullability). Parser annotations remain `TypeRef` values and are converted at check time. Compatibility is directional: `int` and `float` fit `num`; `any` bypasses static compatibility only where explicitly written; a value fits a union if it fits one arm; `null` fits nullable types. Unrelated inferred types do not widen to `any`.

A nullable scalar such as `int?` accepts its scalar type or `null`. A `num?` accepts integers, floating-point values, and `null`. Kyna checks an `any` value when it enters a `num` or nullable binding, return, or function parameter. Typed indexing also checks numeric and nullable elements, including elements written through untyped aliases. Incompatible values report `KRT2200`.

The semantic type module also represents the complete Go-inspired family needed by later language phases: fixed arrays, dynamic slices, maps, pointers, structs, structural interfaces, tuples, directional channels, constrained type parameters, and aliases. These representations do not by themselves make every corresponding construct part of Kyna's source grammar or runtime; the existing Kyna `array<T>` spelling maps to slice semantics, and array literal element types are preserved through indexed access.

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

- `extends` merges parent contracts (a base's members are inherited); a generic parent can be specialized, e.g. `extends Base<int>` binds the parent's type parameter.
- Generic interface parameters (`intf Named<T>`) are instantiated at `implements`/`extends` sites, with type substitution applied to inherited fields, methods, call signatures, and index signatures.
- Optional properties (`name?: T`) are not required of implementing classes or object literals.
- `implements` requires compatible public fields and methods; method parameter and return types are checked after generic substitution.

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
