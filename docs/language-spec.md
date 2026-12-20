# Kyna language specification (1.0 development)

## Lexical rules

UTF-8 source is tracked with byte-accurate spans; whitespace and indentation have no semantic meaning. Python-style `#` line comments are preferred. `//` and `/* ... */` remain accepted. Blocks use `{}` and ordinary statements end with `;`. Identifiers begin with an ASCII letter or `_`. String literals use double quotes and character literals use single quotes.

## Bindings and types

`var` creates a mutable, type-locked binding. `const` creates an immutable binding. A type is inferred from an initializer unless written after `:`. `any` is the explicit dynamic escape hatch. The built-ins are `int`, `float`, `num`, `str`, `char`, `bool`, `null`, `void`, and `any`; `int` and `float` are distinct and both are compatible with `num`. Types are non-nullable by default; `T?` is sugar for `T | null`. The legacy spellings `let`, `set`, and `func` remain accepted as aliases of `var`, `const`, and `fn`.

```kyna
var count: int = 1;
const title = "Kyna";
var maybe: str? = null;
```

Objects are closed: an assignment to a field not present in the object/class shape is rejected by the runtime. Arrays use `[a, b]`, zero-based integer indexing, and are mutable reference values; `len`, `push`, and `pop` are standard-library operations. `null` is a value and `void` describes absence of a function result.

## Functions and control flow

Parameters always have types and calls always use parentheses. Return annotations are optional for safely inferred functions and mandatory contracts when present. `if` requires a parenthesized condition and braced branches and supports `else if` chains. `while (condition)`, `loop { ... }` and `for (init; condition; step)` are loop statements. `break` and `continue` may name a loop label. `switch` selects among constant case values: each arm is `case VALUE: { ... }`, the optional `default` arm must come last, and control does not fall through. A top-level `async fn` call produces a lazy `Future<T>`. An await or scheduled dispatch runs the body and caches its outcome. Awaiting an ordinary value returns it unchanged. See [typed results and deferred calls](type-system.md#tagged-results-and-deferred-calls). `match` accepts enum variants, literals and `_` arms; arms use `=>` and terminate with `;`. `throw value;` raises a typed `Error`; non-Error values become an Error whose `cause` is the original value. `catch (failure)` receives that Error and may inspect `failure.code`, `failure.message`, and `failure.cause`. `finally` runs on normal completion, return, caught failure, and rethrow. VM-generated failures use the same exception path and are catchable. `if` is expression-capable; loops are not.

### Counted loops

```kyna
var total = 0;
for (var i = 0; i < 5; i = i + 1) {
    if (i == 2) { continue; }
    total = total + i;
}
print(total); # 8
```

`for` and `loop` accept the same three clauses in parentheses. Keep both semicolons even when omitting clauses. The initializer runs once and its binding is local to the loop. The condition must be boolean and defaults to true. A `continue` runs the targeted loop’s step before retesting its condition. A `break` skips the step. Use `outer: for (...)` with `continue outer;` or `break outer;` to target a named loop. A function or method named `for` remains callable.

## Objects and classes

Class inheritance is single-parent. Constructors are named `init`, construction uses `new`, and instance access requires explicit `self`. `super.member` resolves a parent member. Unmodified members are private. `protected` is visible to subclasses and `public` is visible everywhere. Static and instance access are distinct. Overrides require `override`, cannot narrow visibility, and must preserve parameter and return contracts. Final classes/methods cannot be extended/overridden. Abstract signatures end in `;`; concrete classes must resolve all abstract methods.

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
