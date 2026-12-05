# Modules

Kyna supports namespace imports and JavaScript-style named/default imports:

```kyna
// legacy namespace import (still supported)
import "./math.kyna" as math;

// JavaScript-style named imports
import { add, sub } from "./math.kyna";

// default export import
import greet from "./math.kyna";

// namespace import
import * as math from "./math.kyna";

export fn add(a: int, b: int): int { return a + b; }
export default fn greet(name: str): str { return "hi " + name; }
export { sub, someValue };
```

- one source file defines a module identity;
- `export` adds a declaration to the module's public table; `export default` marks the default export; `export { a, b }` re-exports named declarations;
- `import "path" as name` loads and caches a module, analyzes it once, then exposes only exports;
- successful checks can reuse resolution edits for dependency modules. Set `KYNA_DISABLE_EXPORT_CACHE` to disable the local cache or set `KYNA_EXPORT_CACHE_DIR` to an absolute cache directory;
- JavaScript-style imports bind each imported name (or the whole namespace for `import * as`) to the module's exported symbols;
- resolution uses the importing file's directory first, followed by configured library roots;
- cycles are diagnosed with an import stack;
- module initialization runs once and in dependency order.

Imports must precede other top-level declarations. Only named top-level declarations can be exported. Namespace reads are live, namespace writes are forbidden, and private declarations are not visible. Resolution canonicalizes the importer-relative candidate before checking repeated `--module-path` roots. Cycles report the full filename chain. Dependencies initialize once in postorder.

A declared dependency key such as `shared` selects the library's `project.entry` module. Use `import { answer } from "shared";` to bind an export from that entry, or use an explicit path such as `"./shared.ky"` to load a local file. See [Importing a project dependency](./package-imports.md) to install and run the same library from a local directory and a pinned Git revision.

A directory passed to `ky check` or `ky run` is a **package**: every `*.kyna` file in that folder (except `*_test.kyna`) shares one namespace without sibling imports. Packages nested under an `internal/` directory may only be imported from the parent tree of that `internal` folder (diagnostic `KSEM1042`).

Source files may use the `.kyna`/`.ky` extension for program modules and `.kyna.d`/`.d.ky`/`.ky.d` for ambient type-definition files. Type-definition files contribute compile-time interfaces only and are never executed.

## Exporting classes

`export class Item` makes the name `Item` available to importing modules.
A class omitted from the module's exports stays local, even if it has public
members. `public class Item {}` is a syntax error. Existing `class` and
`export class` declarations keep their meaning.

Member visibility applies independently to fields, constructors, and methods.
`public` allows access from outside the class, `protected` allows access
from the class and its subclasses, and `private` restricts access to the
class itself. Members default to `private`.

In the two-file example, `item.kyna` exports `Item` with a public constructor
and a public `label()` method that reads a private field. `main.kyna` imports
and constructs `Item`, then prints its label.
[item.kyna](../examples/modules/classes/item.kyna) · [main.kyna](../examples/modules/classes/main.kyna)

Run these commands from the repository root. The second command prints `Notebook`.

```sh
ky check examples/modules/classes/main.kyna
ky run examples/modules/classes/main.kyna
```

Change `export class Item` to `class Item` in `item.kyna` and run the check
again. The import fails with diagnostic `K4004`.

```text
<repo>/examples/modules/classes/main.kyna:1:1: module does not export 'Item'
```

## Type imports and exports

`t.ky` is an ordinary module filename. Exported interfaces and aliases can live
in any `.ky` or `.kyna` file:

```kyna
// types.ky
export type Count = int;
export intf Box<T> { value: T; }

// app.ky
import type { Count, Box } from "./types.ky";
var count: Count = 2;
var box: Box<int> = { value: count };
```

`import type * as types from "./types.ky"` provides qualified annotations such
as `types.Count`. `export type { Count }` exports a local or imported type.
Type-only imports do not initialize their module or its runtime dependencies.
A normal import of an interface or alias also contributes no runtime value.
Using either as a value is an error. Imported function parameters, inferred
results, and generic interface contracts remain checked across module boundaries.
Type re-export lists name existing bindings; direct `export ... from` syntax is
not supported.

For Rust module loading, use `kyna_sdk::modules::ModuleProgram`. The SDK stores successful name-resolution edits under a versioned cache header. It fingerprints module paths, source bytes and dependency stamps with SHA-256. Editor overlays bypass disk cache entries.
