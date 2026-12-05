# Kyna language specification (1.0 development)

## Lexical rules

UTF-8 source is tracked with byte-accurate spans; whitespace and indentation have no semantic meaning. Python-style `#` line comments are preferred. `//` and `/* ... */` remain accepted. Blocks use `{}` and ordinary statements end with `;`. Identifiers begin with an ASCII letter or `_`. String literals use double quotes and character literals use single quotes.

## Bindings and types

`var` creates a mutable, type-locked binding. `const` creates an immutable binding. `any` is the explicit dynamic escape hatch. The built-ins are `int`, `float`, `num`, `str`, `char`, `bool`, `null`, `void`, and `any`; `int` and `float` are distinct and both are compatible with `num`. Types are non-nullable by default; `T?` is sugar for `T | null`. The legacy spellings `let`, `set`, and `func` remain accepted as aliases of `var`, `const`, and `fn`.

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

Parameters always have types and calls always use parentheses. Return annotations are optional for safely inferred functions and mandatory contracts when present. `if` requires a parenthesized condition and braced branches and supports `else if` chains. `while` and `loop (init; condition; increment)` are statements. `break` and `continue` may name a loop label. `switch` selects among constant case values: each arm is `case VALUE: { ... }`, the optional `default` arm must come last, and control does not fall through. `await expr` is a unary prefix operator that binds a pending result (currently a synchronous pass-through that lets `await fetch(...)` style code read naturally; see `examples/language/await_and_network.kyna`). `throw value;` raises a typed `Error`; non-Error values become an Error whose `cause` is the original value. `catch (failure)` receives that Error and may inspect `failure.code`, `failure.message`, and `failure.cause`. `finally` runs on normal completion, return, caught failure, and rethrow. VM-generated failures use the same exception path and are catchable. `if` is expression-capable; loops are not.

### Match expressions

A `match` arm has the form `pattern => result;`. A pattern is either `_`
(the wildcard) or an expression whose type fits the subject type. Numeric
subject and pattern types may also be compared with one another. An
expression pattern uses the same equality rules as `==`.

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

`intf` declares a structural shape. Classes opt in with `implements A, B`; closed object values are checked structurally when used as interface values. Imports create immutable namespaces and expose only declarations explicitly marked `export`. Nested functions are lexical closures: captured bindings remain alive after their declaring call returns, mutable captures are shared by cell, and separate closure factories produce independent state. Traits, generics, richer patterns, and streaming/async networking remain future work.
