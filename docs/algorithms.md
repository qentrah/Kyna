# Array search and tree traversal

Run the [example program](../examples/language/search_and_traversal.kyna)
from the repository root.

```sh
ky check examples/language/search_and_traversal.kyna
ky run examples/language/search_and_traversal.kyna
```

```text
linear hit first
linear misses null null
linear input first other second
binary hits 0 1 4
binary misses -1 -1 -1 -1
binary singleton 0 -1
binary descending 2
binary input [1,3,3,7,9]
preorder ["root","repeat","leaf","repeat","second root"]
preorder empty []
tree unchanged true
```

## Search an unsorted array

Use the shipped `find(values, predicate)` when you want the first matching
element. It calls `predicate(value)` or `predicate(value, index)` in array
order. The index is zero-based. Return `true` for a match and `false` to keep
searching. `find` treats a truthy result as a match. The example compares
integer keys in an `array<Entry>` and returns the first of two records with
the same key.

An empty array or a search with no match returns `null`. An empty array
never calls the predicate. If the array can contain `null`, a matching
`null` and a miss produce the same result. `find` leaves the input alone
and returns the original element, so a returned record still shares its
fields with the record in the array. Keep the array and search keys fixed
inside the predicate.

The search takes up to O(n) time and O(1) extra space, excluding the
predicate's own work. It stops as soon as the predicate succeeds. The
existing builtin covers this operation for both scalar and record arrays.

## Search a sorted array

The example's `binarySearch(values, key, comesBefore)` takes an `array<int>`,
an `int` key, and a `fn(int, int): bool` comparator. Sort the input in the
same order used by the comparator, and keep the order and values fixed during
the search. The comparator must be deterministic and define a strict weak
order. It returns `true` only if its left argument comes before its right
argument. Keys tie when both argument orders return `false`. For example,
use `<` for ascending order and `>` for descending order.

The result is the zero-based index of the first equivalent key. It is `-1`
for an empty array or missing key. The function leaves the input unchanged
and skips validation of sortedness, so results on unsorted input or with an
inconsistent comparator are unspecified.

The search counts the prefix of elements that come strictly before the key.
It tests candidate prefix lengths by trying powers of two in decreasing
order, keeping a step when the last element of the extended prefix still
comes before the key. The next element, if present, is the first possible
match. This uses integer indexing throughout because Kyna's `/` returns a
float. The search takes O(log n) time for a constant-time comparator and
O(log n) extra space for the steps. Those bounds describe the search alone.
An empty array takes constant time and makes no comparator calls.

Keep binary search in the guide for now. The example supplies a usable
first-match policy for integer keys. A general builtin would also have to
choose a contract for key types, comparison and insertion points.

## Traverse records with children

In this example, a tree is a recursive arrangement of records. Each `TreeNode`
has a `label: str` and a `children` array, which is empty at a leaf. The
`preorder` function takes an `array<TreeNode>` of roots. The example uses
the existing arrays and record interfaces described in the
[typed collections guide](typed-collections.md). Kyna rejects recursive
interface declarations, so `TreeNode.children` uses a plain `array` and the
caller supplies child records of the same shape at every level.

Preorder describes the visitation order. The example visits each node before
its descendants and visits siblings and roots in array order. It returns a
fresh array of labels, preserves repeated labels and leaves the records and
their child arrays unchanged. An empty root array returns a fresh empty array.

Supply a finite tree or forest of the stated shape. The example assumes valid
child records and performs no cycle or identity checks. Shared child records
are visited once per occurrence. Runtime call-depth limits bound the depth this
recursive example can handle. For n visited nodes and height h, traversal
takes O(n) time and O(h) extra stack space, plus O(n) space for the output.

Keep traversal in the guide. A traversal builtin would need a shared node
representation, an order such as preorder or breadth-first, and a policy for
shared nodes and cycles. Those choices depend on the caller's data.

## Tree sort

Tree sort is a sorting implementation. It inserts array elements into a
binary search tree and emits them in order. An out-of-place implementation can
leave its input unchanged, return an empty array for empty input, and preserve
ties by keeping all equivalent values in insertion order at each key. It
requires a consistent ordering like the binary-search comparator above. A
balanced tree takes O(n log n) time and O(n) extra storage for the tree.
An unbalanced tree takes expected O(n log n) time for randomly ordered
distinct keys and can take O(n²) time when those keys are already ordered.

There is no separate tree sort builtin or runnable example here. Use the
existing stable [`sort`](stdlib.md#sorting) when the task is ordering an array.
Building a search tree adds storage and balancing work, and teaches a
different data structure from the children-array trees in the traversal example.
