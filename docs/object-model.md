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

Fields support `public`, `protected`, or `private` visibility and can use
`static` to belong to the class. Fields are private by default. The checker
rejects `override` and `abstract` on fields. The parser also accepts `final` on
fields, where it has no effect.

## Field types and initialization

```kyna
class Counter {
    public count = 0;
    public start: int;
    public value: any = 0;
    public label: str? = null;

    public init(start: int) {
        print(self.start); # null
        self.start = start;
        self.count = start + 1;
    }
}

counter = new Counter(4);
counter.value = "ready";
print(counter.start, counter.count, counter.value, counter.label); # 4 5 ready null
```

`count` takes its type from `0`, so a later write of
`counter.count = "five";` is rejected with `expected int, found str`.
`start` takes its type from the annotation, and the assignment in
`init` must supply an `int`. Reading `start` before that assignment
returns `null`. An explicit `any` annotation lets `value` accept both
integers and strings. A field initialized with `null` needs an annotation
such as `str?` or `any`. Each field uses the same type rule whether it
is public, protected, or private.

## Member visibility

Visibility applies to fields, methods, and declared constructors. An unmarked
member is private, including an unmarked `init`. A class with no declared or
inherited `init` can be constructed with no arguments.

| Declaration | Declaring class | Subclass | Outside either class |
| --- | --- | --- | --- |
| `public` | Allowed | Allowed | Allowed |
| `protected` | Allowed | Allowed | Rejected |
| `private` or no modifier | Allowed | Rejected | Rejected |

For example, a class can read its own private field with `self.secret` and
call its private constructor from a factory method. A subclass can read an
inherited protected field with `self.score` and call a protected constructor
with `new Base(...)` from a subclass method. Outside code can read a public
field, call a public method, or construct an instance through a public
`init`. An override may keep or widen the base method's visibility.

### Proposed short public marker

Prefer `pub` for a future alias of `public`. The one-letter `p` saves five
characters and could suggest any of the three visibility modifiers. `pub`
saves three characters and makes the meaning clear alongside `override`.
Both candidate spellings in the table are proposed syntax. The current
`ky check` rejects all six candidate declarations.

| Member | Accepted today | `p` candidate | Preferred `pub` candidate |
| --- | --- | --- | --- |
| Field | `public name: str;` | `p name: str;` | `pub name: str;` |
| Constructor | `public init(): void {}` | `p init(): void {}` | `pub init(): void {}` |
| Override of a public base method | `public override fn label(): str { return "Item"; }` | `p override fn label(): str { return "Item"; }` | `pub override fn label(): str { return "Item"; }` |

If adopted, `pub` would be recognized only in the modifier list before a
class member declaration. Existing names such as `p: str;`, `pub: str;`,
`fn pub(): str { ... }`, and member references such as `self.pub` would
keep their meaning. Both `p` and `pub` work as member names today.

Keep `public`, `private`, and `protected` valid with their existing meanings
and modifier order. Count `pub` as the same visibility as `public` for duplicate
and conflicting modifier checks. Keep the unmarked private default and use
`private` when an explicit marker helps. Use `protected` for subclass access.
These two modifiers keep their full spellings. Use `export class` under the
separate module rule.
[Class exports](modules.md#exporting-classes) · [Visibility issue #23](https://github.com/qentrah/Kyna/issues/23)

## The same data as a plain object

```kyna
const item = { name: "Notebook" };
print(item.name);
```

Use an object literal for data you can describe by its fields, such as a small
configuration value. An object literal with a `name` field has its own shape,
which you can describe with a named interface. Use `new Item(...)` to create
an instance of the named class and run its initialization logic. Classes can
also define methods shared by their instances.

An empty declaration such as `class Item {}` is valid Kyna. A separate `struct`
declaration for data-only records is a possible future design. `ky check`
rejects `struct Item {}` today.

## Teams with scores and coaches

Start with a plain object. Kyna infers the shape from the literal, including
`name: str` and `scores: array<int>`.

```kyna
const team = { name: "Robins", scores: [3, 5] };
print(team.name, team.scores[0]);
```

This prints `Robins 3`. See the [arrays and rows guide](arrays.md) for how
Kyna infers array element types and how to annotate an empty array.

Use `intf Team` to name the fields a team must provide. Declare the nested
object's contract as `Coach` and refer to it in `coach: Coach`. The
`teams: array<Team>` annotation applies the same contract to each element,
including the fields of the nested coach object. The braces create plain
objects directly. A class constructor would use `new` and call `init`.

Save this program as `teams.kyna`, then run `ky check teams.kyna` and
`ky run teams.kyna`.

```kyna
intf Coach {
    name: str;
}

intf Team {
    name: str;
    scores: array<int>;
    coach: Coach;
}

fn totalScores(team: Team): int {
    var total = 0;
    loop (var i = 0; i < len(team.scores); i = i + 1) {
        total = total + team.scores[i];
    }
    return total;
}

const teams: array<Team> = [
    { name: "Robins", scores: [3, 5], coach: { name: "Mina" } },
    { name: "Owls", scores: [4, 6, 2], coach: { name: "Sam" } }
];

var combined = 0;
loop (var i = 0; i < len(teams); i = i + 1) {
    const team = teams[i];
    const total = totalScores(team);
    print(team.name, team.coach.name, total);
    combined = combined + total;
}
print("Combined", combined);
```

```text
Robins Mina 8
Owls Sam 12
Combined 20
```

The function declares `team: Team` and an `int` return type. In the second
loop, Kyna infers `Team` for `team` from `teams[i]` and `int` for `total`
from the function's return type.

To see how the checker handles invalid data, put the `Coach` and `Team`
declarations above each of these snippets in a separate file and run
`ky check` on it.

Omitting the required `coach` field gives
`object does not satisfy interface field requirements`.

```kyna
const team: Team = { name: "Robins", scores: [3, 5] };
```

A string in `array<Team>` fails the element contract. The checker points to
`"Robins"` and reports `teams[0]: expected Team, found str`.

```kyna
const teams: array<Team> = ["Robins"];
```

A string inside a team's score list gives
`teams[0].scores[0]: expected int, found str` at `"five"`.

```kyna
const teams: array<Team> = [{ name: "Robins", scores: ["five"], coach: { name: "Mina" } }];
```

Assigning a string to a score gives `expected int, found str` at the
assignment.

```kyna
const team: Team = { name: "Robins", scores: [3, 5], coach: { name: "Mina" } };
team.scores[0] = "five";
```

See the [source type inventory issue (#29)](https://github.com/qentrah/Kyna/issues/29).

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
