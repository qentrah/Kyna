# Kyna language specification (1.0 development)

## Lexical rules

UTF-8 source is tracked with byte-accurate spans; whitespace and indentation have no semantic meaning. Python-style `#` line comments are preferred. `//` and `/* ... */` remain accepted. Blocks use `{}` and ordinary statements end with `;`. Identifiers begin with an ASCII letter or `_`. String literals use double quotes and character literals use single quotes.

## Bindings and types

A first assignment to a name with no visible binding introduces a mutable
binding in the current scope. The initializer establishes its type, and
later assignments must fit that type. Add an annotation to declare a mutable
binding with a specific type, such as an element type for an empty array.
Use `: any` when the binding should accept values of different types.

```kyna
count = 1;
count = count + 1;
scores: array<int> = [];
scores = [3, 5];
scores[0] = 4;
value: any = 1;
value = "two";
value = true;
```

Assigning `"two"` to `count` reports a type error with a secondary span
at its first assignment. Updating an array element still checks its
element type.

Bare assignment updates the nearest visible binding, including one in an
outer scope. An annotated assignment declares a binding in the current scope
and can shadow an outer binding. A binding declared inside a block or in a
loop initializer stays in that scope. A loop increment can assign to an
existing binding. The initializer resolves names before the new binding
comes into scope, and a read still requires a visible binding. Files and
REPL submissions use the same rules.

`var` remains supported, including in `export var`. Existing programs need
no migration. For new code, use first assignment for ordinary mutable
bindings and keep `var` or an annotation when explicitly declaring a local.
Use `const` for immutable bindings. The legacy spellings `let`, `set`, and
`func` remain aliases of `var`, `const`, and `fn`.

A bare assignment inside a function that would create a local with the
same name as a later module binding in the same file reports
[`KSEM1105`](https://github.com/qentrah/Kyna/issues/106). Move the module
declaration above the function to update shared state. Use `var route = 2.0;`
or `route: float = 2.0;` inside the function to declare a separate local.

```kyna
var route = 0.0;
fn request(): void { route = 2.0; }
request();
print(route);  # 2
```

A misspelled assignment target such as `coutn = count + 1;` can create a
second binding. Kyna currently accepts that statement without an unused-name
warning. Keep initialization at the declaration. Separate `declare` and
binding `init` statements are deferred, including the definite-assignment
rules they would need.

The built-in scalar types include `int`, `float`, `num`, `str`, `char`, and
`bool`. The `int` and `float` types are distinct and both fit `num`.
Types are non-nullable by default. `T?` is shorthand for `T | null`.

For both `var` and `const`, the compiler infers the binding type from the
initializer when the annotation is omitted. When a type is written after
`:`, the initializer must be compatible with that type. Only an explicit
`: any` annotation allows the initializer to be omitted. In that case, the
initial value is `null`, and the usual mutability rules apply.

```kyna
var count: int = 1;
const title = "Kyna";
var maybe: str? = null;
var current: any;
const empty: any;
```

Each of these declarations is rejected with
`a non-any binding requires an initializer`. Annotations such as `int`,
`str`, and `str?` require an initializer. The unannotated declarations
have no initializer to infer a type from.

```kyna
var count: int;
const title: str;
var maybe: str?;
var current;
const empty;
```

Objects are closed: an assignment to a field not present in the object/class shape is rejected by the runtime. Arrays use `[a, b]`, zero-based integer indexing, and are mutable reference values; `len`, `push`, and `pop` are standard-library operations. `null` is a value and `void` describes absence of a function result.

For runnable examples of array declarations, typed rows, and slicing, see the
[arrays and rows guide](arrays.md).

## Functions and control flow

Parameters always have types and calls always use parentheses. Return annotations are optional for safely inferred functions and mandatory contracts when present. `if` requires a parenthesized condition and braced branches and supports `else if` chains. `while (condition)`, `loop { ... }` and `for (init; condition; step)` are loop statements. `break` and `continue` may name a loop label. `switch` selects among constant case values: each arm is `case VALUE: { ... }`, the optional `default` arm must come last, and control does not fall through. A top-level `async fn` call produces a lazy `Future<T>`. An await or scheduled dispatch runs the body and caches its outcome. Awaiting an ordinary value returns it unchanged. See [typed results and deferred calls](type-system.md#tagged-results-and-deferred-calls). `match` accepts enum variants, literals and `_` arms; arms use `=>` and terminate with `;`. `throw value;` raises a typed `Error`; non-Error values become an Error whose `cause` is the original value. `catch (failure)` receives that Error and may inspect `failure.code`, `failure.message`, and `failure.cause`. `finally` runs on normal completion, return, caught failure, and rethrow. VM-generated failures use the same exception path and are catchable. `if` is expression-capable; loops are not.

`match` evaluates its subject once, then evaluates expression patterns in
source order until one compares equal to the subject. Only the selected
arm's result is evaluated. If no expression pattern matches, the wildcard
selects its result. The wildcard must be last. Pattern expressions run at
runtime, so calls in a reached pattern can print, mutate state, or throw
just as they can elsewhere. Patterns after the selected arm are skipped.

```kyna
fn candidate(): int {
    print("checking candidate");
    return 3;
}

fn label(value: int): str {
    return match (value) {
        0 => "zero";
        1 + 1 => "two";
        candidate() => "three";
        _ => "other";
    };
}

print(label(0)); # zero
print(label(2)); # two
print(label(3)); # checking candidate, then three
```

The checker requires a wildcard unless a `bool` subject has both `true`
and `false` as literal patterns. After both Boolean literals, a wildcard
is rejected as unreachable and later expression patterns cannot run.
Duplicate detection compares literal pattern values, including signed
numeric literals. Computed patterns such as `1 + 1` and `candidate()`
are type-checked. Their results do not count toward duplicate detection
or exhaustiveness, even when an expression would always return a literal
value.

## Objects and classes

For a minimal class, its object-literal equivalent, and an array of teams
checked against a named interface, see the
[object model guide](object-model.md).

Class inheritance is single-parent. Constructors are named `init`, construction uses `new`, and instance access requires explicit `self`. `super.member` resolves a parent member. Unmodified members are private. `protected` is visible to subclasses and `public` is visible everywhere. Static and instance access are distinct. Overrides require `override`, cannot narrow visibility, and must preserve parameter and return contracts. Final classes/methods cannot be extended/overridden. Abstract signatures end in `;`; concrete classes must resolve all abstract methods.

An instance or static field declared as `name = expression;` takes its type
from the initializer's checked type, as with first-assignment bindings.
Initializers of type `null`, `any`, or `void` require an explicit annotation,
and the initializer must fit that annotation. The field type is fixed at
declaration and checked on constructor assignments and later writes. It
also participates in inherited member and interface checking.
Visibility is independent of the type.

An annotated field can omit its initializer. It holds `null` until a
successful assignment, even if its declared write type is non-nullable.
The constructor can read that value before assigning the field, and an
accessible field can still read as `null` after construction if it was
never assigned. Fields with initializers keep their checked type on reads. An uninitialized field may still produce a dynamic null. A use that
requires conversion of `null` to a non-nullable type can fail at runtime.


### Parameterless void callbacks

A block arrow `() => { ... }` creates a function value with no parameters and a `void` result. The body runs when the callback is called. It can capture surrounding bindings, reach its closing brace, or exit early with `return;`.

```kyna
const shutdown = () => {
    console.log("Shutting down...");
};
shutdown();
```

`intf` declares a structural shape. Classes opt in with `implements A, B`; closed object values are checked structurally when used as interface values. A top-level `include os;` declares a standard namespace. A local [module](modules.md) can be included by name or path, with an optional `as` alias. Imports create immutable namespaces and expose only declarations explicitly marked `export`. Nested functions are lexical closures: captured bindings remain alive after their declaring call returns, mutable captures are shared by cell, and separate closure factories produce independent state. Interfaces support type parameters. See the [type system](type-system.md) for typed block arrows, callbacks and inherited contracts.

## Numeric operations

`int` and `i64` denote signed 64-bit integers. `float` and `f64` denote
binary64 values. Integer addition, subtraction, multiplication and negation
raise catchable `KRT2204` on overflow. Division with `/` produces a float.
Converting an integer to binary64 can lose precision beyond 53 significant
bits. `intDiv` truncates toward zero and checks signed overflow. Division
and remainder by zero raise `KRT2201`.

The [width proposal (#30)](https://github.com/qentrah/Kyna/issues/30)
defines `i8`, `i16`, `i32`, `i64`, `u8`, `u16`, `u32` and `u64`.
`byte` aliases `u8`. Widths below 64 bits use checked integer ranges
and share the dynamic `int` tag. `u64` retains an unsigned tag and supports
the full range from zero through 18446744073709551615. Declare a literal
above the signed maximum with an explicit `u64` destination.

Use matching operand types for fixed-width arithmetic. Overflow and failed
range conversions raise `KRT2204`. Unsigned negation is a checker error.
Use `u64(n)`, `i64(n)` or a narrower integer conversion to check a numeric
value explicitly. Float-to-integer conversions require a finite integral
value in range. `f32` arithmetic rounds to binary32 and `f64` arithmetic
uses binary64. Conversion to `f32` can lose precision. A finite value that
would become infinite raises a range error during explicit conversion.

## Immutable bytes

`utf8Encode(text)` produces immutable `bytes`. `len(b)` counts octets and
`b[i]` reads a zero-based `u8`. `bytesFromArray` and `bytesToArray` copy
between immutable storage and a mutable `array<u8>`. `utf8Decode(b)` checks
the full sequence. Invalid text raises `KTEXT2001` with the byte offset.

```kyna
const data: bytes = utf8Encode("猫");
const copy = bytesToArray(data);
copy[0] = 0;
print(utf8Decode(data)); # 猫
```
