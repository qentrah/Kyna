# Modules

## Include a namespace

Use `include` at the top level when you want to access a library by name.

```kyna
include os;
include terminal;

print(os.name(), os.architecture());
print(terminal.interactive());
```

Run [the example](../examples/language/include.kyna) with
`ky run examples/language/include.kyna`. Standard namespaces are available
implicitly for compatibility. A bare name such as `os` selects the standard
namespace even when a local file has the same name. The compiler checks the
namespace and its members against the same catalog. The existing Rust host
provides operating system and terminal information to both native Kyna programs
and interactive sessions.

For a local library or installed SDK, use its module name or quote its path.
These are alternative ways to include a file that exports `twice`.

```kyna
// numbers.kyna
export fn twice(n: int): int { return n * 2; }

// main.kyna
include numbers;
print(numbers.twice(21));
```

Writing `include "./numbers.kyna";` gives the same namespace.
Use `include "./my-library.kyna" as lib;` for a filename that cannot serve
as an identifier, or `include "./os.kyna" as localOS;` to select a local
file explicitly. A bare local name can also take an alias. The CLI and
`ModuleProgram` use the same resolver, visibility checks, and initialization
order for includes and imports.

## Use a project in the REPL

Start `ky repl` beside the `numbers.kyna` example or in a project whose entry
directory contains that file. Submit the two lines separately.

```kyna
include numbers;
print(numbers.twice(21));
```

The second line prints `42`. The CLI reads project dependency aliases and
uses the installed revisions in `kyna.lock`. Run `ky install` first for Git
dependencies. For other local modules, the resolver searches the current
directory, any `--module-path DIRECTORY` arguments in order, then the project
entry directory. Starting the REPL does not run the project entry point.

The evaluator keeps one module instance per resolved path, including when
different aliases reach the same file. Type-only imports defer initialization
until a runtime import needs the module. A failed check leaves earlier bindings
and imports intact. Use `:reset` to clear session state and pick up source file
edits, or restart the CLI to refresh the project manifest and lockfile.

Rust embedders can use `kyna_sdk::modules::ModuleSession::new` with a virtual
entry path and `ModuleOptions`. Pass each snippet to `submit`. A
`ModuleSessionError::Check` carries the original file and diagnostic span.
The filesystem-independent `kyna_sdk::Session` still supports standard
namespaces without a project. [Project-aware session requirements](https://github.com/qentrah/Kyna/issues/77)

## Import selected names

Use `import` for individual names, default exports, or type-only dependencies.
Existing namespace imports continue to work.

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

A directory passed to `ky check` or `ky run` is a **package**: every `*.kyna` file in that folder (except `*_test.kyna`) shares one namespace without sibling imports. Packages nested under an `internal/` directory may only be imported from the parent tree of that `internal` folder (diagnostic `KSEM1042`).

Source files may use the `.kyna`/`.ky` extension for program modules and `.kyna.d`/`.d.ky`/`.ky.d` for ambient type-definition files. Type-definition files contribute compile-time interfaces only and are never executed.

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
