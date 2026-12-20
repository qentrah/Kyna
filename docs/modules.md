# Modules

Use a default export for a file’s main entry point. In the backend starter, the application factory is that entry point.

```kyna
# app.kyna
export default fn createApp(): any { return http.server(); }
```

```kyna
# main.kyna
import createApp from "./app.kyna";

const app = createApp();
app.listen();
```

The path selects the module. The name before `from` is local to the importing file, so `import makeServer from "./app.kyna";` lets you call `makeServer()`.

Use a named export when callers select a declaration by name. For example, `export fn register(app: any): void` in the routes module pairs with `import { register } from "./routes/index.kyna";`. Use `import "./routes/index.kyna" as routes;` to group multiple exports under one name and call `routes.register(app)`.

- one source file defines a module identity;
- `export` adds a declaration to the module's public table; `export default` marks the default export; `export { a, b }` re-exports named declarations;
- `import "path" as name` loads and caches a module, analyzes it once, then exposes only exports;
- successful checks can reuse resolution edits for dependency modules. Set `KYNA_DISABLE_EXPORT_CACHE` to disable the local cache or set `KYNA_EXPORT_CACHE_DIR` to an absolute cache directory;
- JavaScript-style imports bind each imported name (or the whole namespace for `import * as`) to the module's exported symbols;
- cycles are diagnosed with an import stack;
- module initialization runs once and in dependency order.

Imports must precede other top-level declarations. Only named top-level declarations can be exported. Namespace reads are live, namespace writes are forbidden, and private declarations are not visible. Cycles report the full filename chain. Dependencies initialize once in postorder.

## Resolving imports

| Spelling | Candidates |
| --- | --- |
| `"shared"` for a declared dependency | The dependency's `[project].entry` in its installed package. |
| `"shared/helpers.ky"` for a declared dependency | The specified file under that dependency's root. An extensionless member or entry also checks `.kyna` and `.ky`. |
| `"./shared.ky"`, `"../lib/shared.ky"`, or an absolute path | The specified filesystem path. Relative paths start at the importing file's directory. |
| `"shared.ky"` or any other filesystem spelling without an explicit path prefix | The importing file's directory and each `--module-path` root, including subpaths in the request. The SDK uses `ModuleOptions::paths` for the same roots. |

An extensionless filesystem spelling also checks `.kyna.d`, `.kyna`, `.d.ky`, `.ky.d`, and `.ky`. A matching directory can supply a package namespace. Canonically identical paths count as one candidate, including paths reached through repeated roots or symlinks. Multiple distinct matches produce `K4006` regardless of root order.

For example, if the importing directory and two search roots each contain `shared.ky`, then `"shared.ky"` reports all three matches. A declared `"shared"` still selects the dependency's entry. Use `"./shared.ky"` for the local file or a parent-relative or absolute path to choose a specific search-root file. Include the extension to choose among files with the same stem in one directory.

Unresolved imports report `K4001` with the requested name and attempted paths, or the package manifest when its entry is missing. `K4005` indicates a declared dependency with a missing installation. These diagnostics and `K4006` mark the quoted module path. The CLI exposes the range in `ky check --json` and `ky run --json`. See [Importing a project dependency](./package-imports.md) for installation examples.

A directory passed to `ky check` or `ky run` is a **package**: every `*.kyna` file in that folder (except `*_test.kyna`) shares one namespace without sibling imports. Packages nested under an `internal/` directory may only be imported from the parent tree of that `internal` folder (diagnostic `KSEM1042`).

Source files may use the `.kyna`/`.ky` extension for program modules and `.kyna.d`/`.d.ky`/`.ky.d` for ambient type-definition files. Type-definition files contribute compile-time interfaces only and are never executed.

## Bundled libraries and colliding names

Use `use std::http;` for the [bundled HTTP namespace](./stdlib.md#bundled-libraries).
Project files and installed dependencies keep using `import`. If the project
has a file called `http.kyna` and an installed dependency declared as `http`
in `kyna.toml`, give each a distinct binding.

```kyna
use std::http;
import "./http.kyna" as localHttp;
import "http" as packageHttp;
```

`http` refers to the bundled library, `localHttp` to the file next to the
importing file, and `packageHttp` to the dependency's entry module. To keep
`http` for the local module, use `use std::http as bundledHttp;` and
`import "./http.kyna" as http;`.

Give each explicit import in a file a distinct binding. Bundled bindings are
file-local, including in directory packages. A bundled binding can take the
name of an injected namespace. See [Importing a project dependency](./package-imports.md) for setup.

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
To forward a type and a value through a module, import each binding and then
list it in an export declaration.

```kyna
// facade.ky
import type { Count } from "./types.ky";
import { add } from "./math.ky";

export type { Count };
export { add };
```

Direct `export ... from` syntax is unsupported.

For Rust module loading, use `kyna_sdk::modules::ModuleProgram`. The SDK stores successful name-resolution edits under a versioned cache header. It fingerprints module paths, source bytes and dependency stamps with SHA-256. Editor overlays bypass disk cache entries.

### Short type filenames

Use `user.t.ky` for a declaration module. For example, `import type { UserSummary } from "../types/user.t.ky";` imports the interface for checking. Keep function bodies in a separate `.ky` or `.kyna` implementation module.

### Local includes and interactive projects

`include numbers;` resolves a local file or installed package as a namespace. For a specific file use `include "./numbers.ky" as numbers;`. A bundled name like `include os;` selects the standard namespace. Quote the path for a local file with the same name. Existing named and type-only imports still work.

In `ky repl` submit the include and then call `print(numbers.twice(21))` on the next line. The project entry directory and extra `--module-path DIRECTORY` locations participate in lookup. Initializers run once per session, including across aliases. Use `:reset` to reload edited dependencies. Failed checks leave the last working bindings intact. SDK callers can use `modules::ModuleSession` with a virtual entry path and module options. The original `Session` remains filesystem-free. See [#77](https://github.com/qentrah/Kyna/issues/77).

Function argument mismatches now highlight the supplied expression, including in a module-qualified call ([#108](https://github.com/qentrah/Kyna/issues/108)).
