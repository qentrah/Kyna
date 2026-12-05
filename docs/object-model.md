# Object model

## A minimal class

```kyna
class Item {
    public name: str;

    public init(name: str) {
        self.name = name;
    }
}

const item = new Item("Notebook");
print(item.name);
```

`name` is a string field, and `public` lets code outside the class read it.
`new Item("Notebook")` calls `init`, where `self` refers to the new instance.
The assignment stores the parameter in the instance's field. The program prints
`Notebook`.

## The same data as a plain object

```kyna
const item = { name: "Notebook" };
print(item.name);
```

Use an object literal for data you can describe by its fields, such as a small
configuration value. Use a class when functions need to refer to a specific
type such as `Item`, or when instances should share initialization logic or
methods. An object literal with a `name` field has its own shape. An `Item`
instance has the named class type.

An empty declaration such as `class Item {}` is valid Kyna. A separate `struct`
declaration for data-only records is a possible future design. `ky check`
rejects `struct Item {}` today.

## Inheritance and interfaces

A class can use `extends` to inherit from one parent class. The runnable class
example shows `Dog` extending `Animal` and overriding `speak`.
[Inheritance example](../examples/classes.kyna)

A class can name multiple interface contracts with `implements`. `intf`
declares a structural contract, so closed object values are checked by their
shape when assigned or passed to an interface type. Interfaces supply contracts
for fields and methods.

Generic declarations will be represented as type parameters with optional upper bounds, for example `class Box<T>` and `fn first<T>(items: List<T>): T`. Instantiation specializes types in the analyzer; runtime class/function objects remain monomorphic and carry no source-language type erasure surprises. Generic constraints are checked before interpretation.

Unmodified members are private. The analyzer enforces protected/public access, static versus instance access, explicit and compatible overrides, final restrictions, abstract obligations, constructor arguments, and return paths. Traits and generics remain reserved syntax/design work and are not silently treated as `any`.
