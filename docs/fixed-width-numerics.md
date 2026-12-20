# Fixed-width numerics and bytes

This design specifies future language behavior for
[issue #30](https://github.com/qentrah/Kyna/issues/30). The current CLI accepts
`int`, `float`, and `num`. The width spellings, conversions, and `bytes` APIs
below require implementation. The final section runs on today's CLI.

## Types and aliases

| Family | Built-in spellings | Representation |
| --- | --- | --- |
| Signed integers | `i8`, `i16`, `i32`, `i64` | Two's complement, from −2^(N−1) through 2^(N−1)−1 |
| Unsigned integers | `u8`, `u16`, `u32`, `u64` | From 0 through 2^N−1 |
| Floating point | `f32`, `f64` | IEEE 754 binary32 and binary64, respectively |
| Binary data | `bytes` | Immutable contiguous sequence of octets |

`int` is an exact alias of `i64`, `float` of `f64`, and `byte` of `u8`.
Aliases share type identity in declarations, assignments, and generic arguments.
Existing diagnostics and dynamic type names for `int` and `float` keep their
current spellings. `num` remains the numeric supertype, accepting every listed
numeric scalar and retaining the value's concrete numeric type. The first set
of widths ends at 64 bits and includes only binary floating point. Wider,
pointer-sized, half-precision, and decimal types are outside this design.

## Literals and inference

- An unconstrained integer literal infers `int`. A literal with a decimal
  point infers `float`. The same defaults apply in `num`, `any`, and union
  contexts with multiple numeric alternatives. The literal grammar stays the
  same, with width selected by context.
- A single concrete expected integer type in a binding, assignment, argument,
  return, or annotated array element gives an integer literal that type if it
  fits. Check the signed literal as a whole, so `-128` fits `i8`. Diagnose an
  out-of-range literal at its source span. A single concrete expected float
  type rounds a floating literal directly to that format, with ties to even.
  Diagnose a literal that rounds to infinity.
- An unannotated array of homogeneous numeric literals uses their default types.
  A binding annotated `array<u8>` checks every literal element as `u8`. Already
  typed expressions use the conversion rules below. Assignment context does
  not change the width of an arithmetic expression.

## Conversions and arithmetic

Assignment, arguments, and returns allow implicit widening within the same
integer signedness, unsigned-to-signed widening when the destination can hold
the entire source range (such as `u8` to `i16`), and `f32` to `f64`. Widening
applies to scalar values. Mutable arrays keep their element type at assignment
boundaries, so `array<u8>` cannot be assigned to `array<u16>`.

Use an explicit checked conversion `Target(value)` for narrowing, signed to
unsigned, unsigned to signed with an insufficient destination range, or any
integer/float conversion at those boundaries. Integer-to-integer conversions
check the destination range. Float-to-integer conversions require a finite,
integral value in range. Integer-to-float and finite float-to-float conversions
round to nearest, ties to even, and reject a result that overflows to infinity.
Float narrowing permits rounding to a subnormal or signed zero and preserves
infinities and NaN as such when the source already has those values. A failed
explicit conversion throws a catchable range error at the conversion call,
including when its argument is a literal. A statically out-of-range literal
used directly in a typed slot is a checker diagnostic.

For the new widths, binary numeric operators require operands of the same
concrete type. Convert operands explicitly to combine widths. The existing
`int` and `float` operator rules still apply to `i64` and `f64` aliases,
including existing mixed arithmetic. Integer addition, subtraction,
multiplication, and signed negation check the concrete result width and raise
`KRT2204` on overflow. Unsigned subtraction below zero raises the same error,
and unary negation on a typed unsigned operand is a checker error.
Integer `/` produces `f64` as it does for `int`, including the rounding needed
to represent large operands. `%` uses integer operands, returns their type,
and raises the existing `KRT2201` for a zero divisor. The remainder of the
signed minimum divided by `-1` is zero. Floating arithmetic rounds in its
result format and uses IEEE 754 infinities and NaNs. There is no implicit
integer wrapping or saturation.

## Byte buffers and UTF-8

`array<u8>` is an ordinary mutable array with checked byte elements. `bytes`
owns a contiguous immutable buffer, supports `len` and zero-based `u8`
indexing, and can represent every octet sequence. Use explicit copying
conversions `bytesFromArray(array<u8>): bytes` and
`bytesToArray(bytes): array<u8>` so array mutations cannot change a buffer.
Multi-byte numeric fields require an explicit endianness at the serialization
boundary. A buffer carries bytes in order without an implicit field layout.

The proposed `utf8Encode(str): bytes` and `utf8Decode(bytes): str` are the text
boundary. Encoding emits the UTF-8 bytes for the original Unicode scalars.
Decoding validates the full sequence and raises `KTEXT2001` at the first
invalid sequence's zero-based byte offset, including truncated sequences,
overlong encodings, surrogate encodings, and values above U+10FFFF. Both
operations preserve NUL and U+FEFF and perform no normalization or replacement.
Text length counts Unicode scalars and buffer length counts octets. Future
binary file and network APIs can accept and return `bytes` directly. Existing
`writeFile` and `readFile` remain text APIs.

## Boundary cases

These expressions use **future syntax and APIs**.

| Case | Proposed expression | Expected result |
| --- | --- | --- |
| Largest byte | `u8(255)` | Byte value `255` |
| One above the largest byte | `u8(256)` | Catchable range error |
| Negative to unsigned | `u8(-1)` | Catchable range error |
| UTF-8 round trip | `utf8Decode(utf8Encode("é🙂"))` | `"é🙂"`, encoded as `C3 A9 F0 9F 99 82` |

The [runnable example](../examples/language/numeric_byte_boundaries.kyna) uses
an `int` range guard that returns `null` on rejection, then writes and reads
UTF-8 through today's text file APIs. Run from a temporary directory because
the example creates `numeric-byte-boundaries.txt` there.

```sh
ky check /path/to/Kyna/examples/language/numeric_byte_boundaries.kyna
ky run /path/to/Kyna/examples/language/numeric_byte_boundaries.kyna
```

```text
largest byte 255
above largest byte rejected
negative to unsigned rejected
UTF-8 round trip é🙂
```
