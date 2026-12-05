# Typed collections and compound values

[Issue #31](https://github.com/qentrah/Kyna/issues/31) compares five collection
use cases. The examples under **Proposed forms** describe future syntax.
The [source type inventory](type-system.md) tracks current support from
[#29](https://github.com/qentrah/Kyna/issues/29).
The [algorithms guide](algorithms.md) shows search and traversal with the
available arrays and records.

## Choosing a shape

| Use case | Available today | Proposed form |
| --- | --- | --- |
| Vector with exactly three integer coordinates | A closed object with `x`, `y`, and `z` fields required by an `intf Vector3` contract | `array<int, 3>` for an indexed, fixed-length vector |
| Resizable list of scores | `array<int>` with indexing and `push`/`pop` | Use the existing type |
| Dictionary keyed by user input | `array<Entry>` with a string key and a typed value in each entry, searched by key | `Map<str, int>` |
| Set of unique IDs | `array<int>` with a membership check before insertion | `Set<int>` |
| Return a token and the next offset | A closed object returned as `ScanResult`, an interface with `text: str` and `next: int` | `(str, int)` when positions suffice |

## Working examples

The [runnable program](../examples/language/typed_collections.kyna) exercises
initialization, access, and mutation for all five cases.

```sh
ky check examples/language/typed_collections.kyna
ky run examples/language/typed_collections.kyna
```

```text
vector 1 5 3
list 3 15 30 99
dictionary 1 1 2 2
set true false true 1
return a 2
```

- **Vector.** Initialize the three named fields with integer values and read or
  write them through dot access. The interface requires these fields. The
  literal fixes the actual object's field set, and the alias in the example
  refers to the same object.
- **List.** Initialize with `[10, 20]` or use an annotated empty literal such
  as `const scores: array<int> = [];`. A zero-based `int` index reads or
  replaces an existing element. Out-of-bounds indexing raises `KRT2104`.
  `push` appends an element and `pop` removes the last one, returning
  `null` when empty. The checker enforces `int` for indexed writes and
  `push` through the typed binding. Assigning or passing an array shares its
  storage. `slice(start, end)` creates an independent outer array with a
  shallow copy of the elements. Nested reference values remain shared.
  `const` fixes the binding and permits updates to the array's contents.
- **Dictionary.** Start with `const counts: array<Entry> = [];`. The
  `Entry` contract declares `key: str` and `count: int`. The tally function
  searches by the supplied string, updates an existing count, or appends a new
  entry. Lookup and uniqueness depend on the insertion routine and a linear
  scan. The caller and tally function share the entry array and its objects.
  Closed objects can use computed string keys to access existing fields.
  Adding a key discovered from user input requires a container whose key set
  can grow.
- **Set.** Start with `const ids: array<int> = [];`. Test membership with
  `ids.contains(id)`. The insertion function accepts an integer and returns
  `false` for an existing ID. The array remains ordered and shared with the
  caller. Every writer must use the insertion function to maintain uniqueness.
- **Two-value return.** Return `{ text: ..., next: ... }` under the
  `ScanResult` contract and read the fields by name. Returning, assigning,
  or passing the object shares it. A write to `next` must use an `int`
  and is visible through aliases.

### Rejected examples

Run each snippet in a separate file with `ky check`. Both report
`KSEM1505` with `expected int, found str`.

```kyna
const scores: array<int> = [10];
scores[0] = "fifteen";
```

```kyna
intf ScanResult { text: str; next: int; }
const result: ScanResult = { text: "a", next: 1 };
result.next = "two";
```

This file passes `ky check`. Running it with `ky run` raises `KRT2105`
with `unknown field 'extra' on closed object`. Passing `"next"` instead
updates the existing field.

```kyna
fn update(key: str): void {
    const result: object = { text: "a", next: 1 };
    result[key] = 2;
}
update("extra");
```

## Proposed forms

### Fixed-size vector

```text
var vector: array<int, 3> = [1, 2, 3];
var copy = vector;
copy[1] = 5;
print(vector[1], copy[1]);  # 2 5
```

The nonnegative compile-time length is part of the type. An annotated literal
must have exactly that many elements, each checked against the element type.
Indexing uses a zero-based `int`. An out-of-range constant index is a checker
error, and a dynamic index is bounds-checked at runtime. A `var` vector
permits replacement of an existing slot with a compatible value. A `const`
vector forbids replacing its slots. The type has no size-changing operations.
Assignment, argument passing, and returns copy the slots. A reference stored
in a slot still points to the same referent. Converting a dynamic array to a
fixed array requires an explicit length check before creating fixed storage.

The [numeric and bytes design](fixed-width-numerics.md) specifies the future
width types. A vector may use one as its element type after that feature lands.
`array<u8>` remains a mutable, resizable byte-element array in that design,
and `bytes` owns an immutable contiguous buffer. A borrowed slice type
remains undecided. Existing `.slice(start, end)` keeps its shallow-copy
semantics.

### Dictionary

```text
const counts: Map<str, int> = mapNew();
fn tally(counts: Map<str, int>, word: str): void {
    if (counts.has(word)) {
        counts.set(word, counts.get(word) + 1);
    } else {
        counts.set(word, 1);
    }
}
tally(counts, "red");
tally(counts, "red");
print(counts.get("red"));  # 2
```

`mapNew()` creates an empty map with key and value types supplied by its
context. `set(key, value)` inserts or replaces a value, `has(key)` tests for
presence, and `get(key)` returns a `V` or raises a missing-key error. This
allows a present nullable value to remain distinct from a missing key.
Callers can also remove an entry with `remove(key)`, which returns whether
it was present. Keys and values must satisfy their declared types. The
initial key types are `str`, `char`, `bool`, and `int`, plus the integer
widths from #30 as they become available. Keys use exact equality, including
case-sensitive string comparison without normalization. The map owns its
entries and is a mutable reference value. Passing or assigning it shares
inserts, updates, and removals. The existing `map(values, transform)`
function continues to transform arrays.

### Set

```text
const ids: Set<int> = setNew();
ids.add(7);         # true
ids.add(7);         # false, still one member
ids.contains(7);    # true
```

`setNew()` creates an empty set with an element type supplied by context.
Use the same eligible scalar types and equality rules as for map keys.
`add(id)` and `remove(id)` return whether membership changed. Access is
by membership, with no positional indexing. Passing or assigning the set
shares its mutable membership storage. The spelling `Set<T>` also leaves
the existing lowercase `set` binding keyword available.

### Two-value return

```text
fn scanToken(input: str, start: int): (str, int) {
    return (textSlice(input, start, start + 1), start + 1);
}
const result = scanToken("ab", 0);
print(result[0], result[1]);  # a 1
```

The tuple type fixes the arity, order, and type of each slot. A literal
initializes all slots. A compile-time integer index selects a slot and its
type, with an out-of-range index rejected by the checker. Slots are immutable.
A `var` binding can be rebound to a new tuple of the same type. Assignment,
argument passing, and return preserve value semantics for the tuple's slots.
Reference-valued elements continue to share their referents.

Use an interface and closed object when field names convey meaning. The
[named-type guide](object-model.md#the-same-data-as-a-plain-object) from
[#21](https://github.com/qentrah/Kyna/issues/21) also shows when a class adds
initialization and behavior. A separate data-only `struct` declaration
remains undecided.
