# Arrays and rows

Write `array<T>` for an array whose elements have type `T`. An empty literal
`[]` has no elements to infer a type from, so use an annotation such as
`var scores: array<int> = [];` to declare an empty integer array. When a
nonempty literal contains elements of the same type, Kyna can infer that type.
For example, `[10, 20]` gives `array<int>` and `["red", "blue"]` gives
`array<str>`.

Each item in a literal gets its own expression budget. A literal can hold
1,024 integer samples while deeply nested literals and overly complex individual
expressions still produce diagnostics. See [#86](https://github.com/qentrah/Kyna/issues/86).

When a fresh array has an interface element type, Kyna checks each element
against that contract. Optional fields can differ between elements.
Compact assignments such as `xs:array<int>=[1];` work too. A space before
the equals sign improves readability. Comparisons still use `>=`.

```kyna
intf Actor { x: float; label?: str; }
const actors: array<Actor> = [{x: 1.0}, {x: 2.0, label: "Lift"}];
actors[1].x = actors[1].x + 0.5;
print(actors[1].x);
```

Kyna keeps existing mutable arrays invariant. Assigning an existing array
with a more specific element type to a wider one could let a caller write
values that the original reader cannot handle. Missing required fields in
literals identify the element path. An invalid `push` or `setAt` points to
the value in the original source.
See [#44](https://github.com/qentrah/Kyna/issues/44),
[#87](https://github.com/qentrah/Kyna/issues/87),
[#89](https://github.com/qentrah/Kyna/issues/89) and
[#90](https://github.com/qentrah/Kyna/issues/90).

An `array<array<int>>` stores integer arrays as its elements. The inner arrays
can have different lengths. Indexes start at zero, so `grid[0]` gives the first
row as an `array<int>`, and `grid[0][1]` gives its second cell as an `int`.
Pass a row to a function that takes `array<int>`, or use a cell directly in
integer arithmetic.

Save this program as `arrays.kyna`, then run `ky check arrays.kyna` and
`ky run arrays.kyna`.

```kyna
fn sumRow(row: array<int>): int {
    var total = 0;
    loop (var i = 0; i < len(row); i = i + 1) {
        total = total + row[i];
    }
    return total;
}

var scores: array<int> = [];
const points = [10, 20];
const colors: array<str> = ["red", "blue"];
print("arrays", len(scores), points[1], colors[1]);

var grid: array<array<int>> = [[1, 2], [3]];
var row = grid[0];
print("grid", sumRow(row), sumRow(grid[1]), grid[0][0] + grid[1][0]);

row[0] = 7;
print("row edit", grid[0][0]);

var cells = row.slice(0, 1);
cells[0] = 8;
print("cell slice", len(cells), cells[0], grid[0][0]);

var rows = grid.slice(0, 1);
rows[0][0] = 9;
print("shared row", grid[0][0]);
rows[0] = [10];
print("replaced row", rows[0][0], grid[0][0]);
```

```text
arrays 0 20 blue
grid 3 3 4
row edit 7
cell slice 1 8 7
shared row 9
replaced row 10 9
```

Selecting `grid[0]` gives a reference to the existing row, so writing `row[0]`
changes `grid[0][0]`. Calling `slice(start, end)` creates a new array with
elements from `start` up to but excluding `end`. Slicing a row copies its
integer cells, so changing `cells[0]` leaves the row's cell unchanged. Slicing
the grid copies references to its rows. Editing a cell through `rows[0]`
therefore affects the shared row, while replacing `rows[0]` changes only the
slice's outer array.

Save the following as `invalid_cell.kyna` and run `ky check invalid_cell.kyna`.
The checker reports `expected int, found str` on the assignment.

```kyna
var grid: array<array<int>> = [[1, 2], [3]];
grid[0][0] = "oops";
```

Use `int` for the integer elements in these examples. The
[fixed-width numeric and bytes design](fixed-width-numerics.md) specifies
future element types such as `u8` and `i32` and how `array<u8>` relates to `bytes`.

For an array of objects that each contain an array field, see
[Teams with scores and coaches](object-model.md#teams-with-scores-and-coaches).
