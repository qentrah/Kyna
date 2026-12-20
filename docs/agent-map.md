# Kyna agent map

Generated from tracked paths and [rules.json](../rules.json).
Run from the workspace root with Python 3.11 or newer.

```sh
python3 -B tests/tooling/agent_map.py "unicode scalar range"
python3 -B tests/tooling/agent_map.py --references text_range
python3 -B tests/tooling/agent_map.py --owner kyna-compiler --json
python3 -B tests/tooling/agent_map.py --file crates/kyna-runtime/src/text/index.rs
```

Search returns candidate locations. Confirm actual callers in source.
A dash means no standalone contract is registered for that file. Package tests may still apply.
See [the architecture guide](architecture.md) for the replacement procedure.

## Repository areas

| Area | Paths | Responsibility | Check |
|---|---|---|---|
| workspace | .gitignore, Cargo.lock, Cargo.toml, LICENSE, Makefile, kyna-stdlib-test.txt, rules.json, containers/, .devcontainer/ | Workspace metadata and reproducible environments | cargo metadata --no-deps --locked --format-version 1 |
| delivery | .github/, build_tools/, tools/npm-installer/, tools/wasm/, tools/package-vscode.sh, install.sh, install.ps1 | CI, release archives and installers. Preserve native payloads and checksums. | Verify the affected workflow or installer against a staged archive. |
| editor | editors/ | Editor integration through CLI diagnostics and source ranges | npm --prefix editors/vscode-kyna test |
| examples | examples/, templates/ | Runnable Kyna programs and generated projects | Run ky check and the relevant example or generated project. |
| tests | tests/ | Regression cases, consumers and architecture checks | Run the fixture through its owning test harness. |
| benchmarks | tools/benchmark/ | Checked workloads, measurement and reporting | python3 -B -m unittest discover -s tools/benchmark/pr |
| documentation | *.md, docs/, tools/recording/, tools/render-cli-screenshot.py | Guides, benchmark evidence and demonstrations | Verify links, examples and measured commit identifiers. |

## ky

Terminal, commands, projects and dependency management

Retest ky

`python3 -B tests/tooling/verify_isolation.py --owner ky`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [arguments.rs](../crates/ky/src/arguments.rs) | [arguments](../tests/units/arguments.rs) | [lib.rs](../crates/ky/src/lib.rs) |
| [bin/kyna.rs](../crates/ky/src/bin/kyna.rs) | — | — |
| [bundle.rs](../crates/ky/src/bundle.rs) | — | — |
| [check.rs](../crates/ky/src/check.rs) | — | — |
| [dependencies.rs](../crates/ky/src/dependencies.rs) | — | — |
| [dev.rs](../crates/ky/src/dev.rs) | — | — |
| [lib.rs](../crates/ky/src/lib.rs) | — | — |
| [main.rs](../crates/ky/src/main.rs) | — | — |
| [metrics.rs](../crates/ky/src/metrics.rs) | — | — |
| [project.rs](../crates/ky/src/project.rs) | — | — |
| [repl.rs](../crates/ky/src/repl.rs) | — | — |
| [repl/editor.rs](../crates/ky/src/repl/editor.rs) | — | — |
| [run_child.rs](../crates/ky/src/run_child.rs) | — | — |
| [scaffold.rs](../crates/ky/src/scaffold.rs) | — | — |
| [scaffold/route.rs](../crates/ky/src/scaffold/route.rs) | — | — |
| [self_manage.rs](../crates/ky/src/self_manage.rs) | — | — |
| [source_tools.rs](../crates/ky/src/source_tools.rs) | — | — |
| [source_tools/format.rs](../crates/ky/src/source_tools/format.rs) | — | — |

## kyna-sdk

Rust entry points, module loading, execution and diagnostics

Retest kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-sdk`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [lib.rs](../crates/kyna-sdk/src/lib.rs) | — | — |
| [modules/cache.rs](../crates/kyna-sdk/src/modules/cache.rs) | — | — |
| [modules/imports.rs](../crates/kyna-sdk/src/modules/imports.rs) | — | — |
| [modules/loader.rs](../crates/kyna-sdk/src/modules/loader.rs) | — | — |
| [modules/mod.rs](../crates/kyna-sdk/src/modules/mod.rs) | — | — |
| [modules/package.rs](../crates/kyna-sdk/src/modules/package.rs) | — | — |
| [modules/resolution.rs](../crates/kyna-sdk/src/modules/resolution.rs) | — | — |
| [modules/scopes.rs](../crates/kyna-sdk/src/modules/scopes.rs) | — | — |
| [modules/session.rs](../crates/kyna-sdk/src/modules/session.rs) | — | — |
| [modules/source_map.rs](../crates/kyna-sdk/src/modules/source_map.rs) | — | — |
| [modules/source_map/origin.rs](../crates/kyna-sdk/src/modules/source_map/origin.rs) | [origin](../tests/units/origin.rs) | [source_map.rs](../crates/kyna-sdk/src/modules/source_map.rs) |

## kyna-compiler

Language syntax, semantics, evaluator and code generation

Retest kyna-compiler → kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-compiler`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [backend.rs](../crates/kyna-compiler/src/backend.rs) | — | — |
| [backend/expressions.rs](../crates/kyna-compiler/src/backend/expressions.rs) | — | — |
| [backend/expressions/immediate.rs](../crates/kyna-compiler/src/backend/expressions/immediate.rs) | — | — |
| [backend/expressions/operators.rs](../crates/kyna-compiler/src/backend/expressions/operators.rs) | — | — |
| [backend/integers.rs](../crates/kyna-compiler/src/backend/integers.rs) | — | — |
| [backend/literals.rs](../crates/kyna-compiler/src/backend/literals.rs) | — | — |
| [backend/local_arrays.rs](../crates/kyna-compiler/src/backend/local_arrays.rs) | — | — |
| [backend/local_arrays/binary.rs](../crates/kyna-compiler/src/backend/local_arrays/binary.rs) | — | — |
| [backend/local_arrays/dot.rs](../crates/kyna-compiler/src/backend/local_arrays/dot.rs) | — | — |
| [backend/local_arrays/integer.rs](../crates/kyna-compiler/src/backend/local_arrays/integer.rs) | — | — |
| [backend/local_arrays/rows.rs](../crates/kyna-compiler/src/backend/local_arrays/rows.rs) | — | — |
| [backend/local_arrays/scaled_add.rs](../crates/kyna-compiler/src/backend/local_arrays/scaled_add.rs) | — | — |
| [backend/local_arrays/slices.rs](../crates/kyna-compiler/src/backend/local_arrays/slices.rs) | — | — |
| [backend/local_arrays/tests.rs](../crates/kyna-compiler/src/backend/local_arrays/tests.rs) | — | — |
| [backend/local_arrays/windows.rs](../crates/kyna-compiler/src/backend/local_arrays/windows.rs) | — | — |
| [backend/loop_arrays.rs](../crates/kyna-compiler/src/backend/loop_arrays.rs) | — | — |
| [backend/native.rs](../crates/kyna-compiler/src/backend/native.rs) | — | — |
| [backend/native/precompiled.rs](../crates/kyna-compiler/src/backend/native/precompiled.rs) | — | — |
| [backend/native/toolchain.rs](../crates/kyna-compiler/src/backend/native/toolchain.rs) | — | — |
| [backend/native/wasm.rs](../crates/kyna-compiler/src/backend/native/wasm.rs) | — | — |
| [backend/native/wasm/exports.rs](../crates/kyna-compiler/src/backend/native/wasm/exports.rs) | — | — |
| [backend/native/wasm/validate.rs](../crates/kyna-compiler/src/backend/native/wasm/validate.rs) | — | — |
| [backend/selection.rs](../crates/kyna-compiler/src/backend/selection.rs) | — | — |
| [backend/statements.rs](../crates/kyna-compiler/src/backend/statements.rs) | — | — |
| [build_cache.rs](../crates/kyna-compiler/src/build_cache.rs) | — | — |
| [evaluator.rs](../crates/kyna-compiler/src/evaluator.rs) | — | — |
| [evaluator/builtins.rs](../crates/kyna-compiler/src/evaluator/builtins.rs) | — | — |
| [evaluator/expression.rs](../crates/kyna-compiler/src/evaluator/expression.rs) | — | — |
| [evaluator/tests.rs](../crates/kyna-compiler/src/evaluator/tests.rs) | — | — |
| [frontend.rs](../crates/kyna-compiler/src/frontend.rs) | — | — |
| [frontend/branches.rs](../crates/kyna-compiler/src/frontend/branches.rs) | — | — |
| [frontend/builtins.rs](../crates/kyna-compiler/src/frontend/builtins.rs) | — | — |
| [frontend/classes.rs](../crates/kyna-compiler/src/frontend/classes.rs) | — | — |
| [frontend/classes/members.rs](../crates/kyna-compiler/src/frontend/classes/members.rs) | — | — |
| [frontend/closures.rs](../crates/kyna-compiler/src/frontend/closures.rs) | — | — |
| [frontend/contracts.rs](../crates/kyna-compiler/src/frontend/contracts.rs) | — | — |
| [frontend/declarations.rs](../crates/kyna-compiler/src/frontend/declarations.rs) | — | — |
| [frontend/decoded.rs](../crates/kyna-compiler/src/frontend/decoded.rs) | — | — |
| [frontend/enums.rs](../crates/kyna-compiler/src/frontend/enums.rs) | — | — |
| [frontend/expressions.rs](../crates/kyna-compiler/src/frontend/expressions.rs) | — | — |
| [frontend/expressions/index.rs](../crates/kyna-compiler/src/frontend/expressions/index.rs) | — | — |
| [frontend/expressions/operators.rs](../crates/kyna-compiler/src/frontend/expressions/operators.rs) | — | — |
| [frontend/extra_builtins.rs](../crates/kyna-compiler/src/frontend/extra_builtins.rs) | — | — |
| [frontend/flow.rs](../crates/kyna-compiler/src/frontend/flow.rs) | — | — |
| [frontend/generics.rs](../crates/kyna-compiler/src/frontend/generics.rs) | — | — |
| [frontend/inspection.rs](../crates/kyna-compiler/src/frontend/inspection.rs) | — | — |
| [frontend/interfaces.rs](../crates/kyna-compiler/src/frontend/interfaces.rs) | — | — |
| [frontend/interfaces/members.rs](../crates/kyna-compiler/src/frontend/interfaces/members.rs) | — | — |
| [frontend/intern.rs](../crates/kyna-compiler/src/frontend/intern.rs) | — | — |
| [frontend/lexer.rs](../crates/kyna-compiler/src/frontend/lexer.rs) | — | — |
| [frontend/literals.rs](../crates/kyna-compiler/src/frontend/literals.rs) | — | — |
| [frontend/loops.rs](../crates/kyna-compiler/src/frontend/loops.rs) | — | — |
| [frontend/parser.rs](../crates/kyna-compiler/src/frontend/parser.rs) | — | — |
| [frontend/parser/calls.rs](../crates/kyna-compiler/src/frontend/parser/calls.rs) | — | — |
| [frontend/parser/collections.rs](../crates/kyna-compiler/src/frontend/parser/collections.rs) | — | — |
| [frontend/scientific_builtins.rs](../crates/kyna-compiler/src/frontend/scientific_builtins.rs) | — | — |
| [frontend/scope.rs](../crates/kyna-compiler/src/frontend/scope.rs) | — | — |
| [frontend/service_builtins.rs](../crates/kyna-compiler/src/frontend/service_builtins.rs) | — | — |
| [frontend/tests.rs](../crates/kyna-compiler/src/frontend/tests.rs) | — | — |
| [gui_project.rs](../crates/kyna-compiler/src/gui_project.rs) | — | — |
| [host.rs](../crates/kyna-compiler/src/host.rs) | — | — |
| [lib.rs](../crates/kyna-compiler/src/lib.rs) | — | — |
| [source.rs](../crates/kyna-compiler/src/source.rs) | — | — |
| [source/punctuation.rs](../crates/kyna-compiler/src/source/punctuation.rs) | [punctuation](../tests/units/punctuation.rs) | [source.rs](../crates/kyna-compiler/src/source.rs) |

## kyna-runtime

Kyna values, operations, callbacks and host conversion

Retest kyna-runtime → kyna-compiler → kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-runtime`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [array_methods.rs](../crates/kyna-runtime/src/array_methods.rs) | — | — |
| [array_slices.rs](../crates/kyna-runtime/src/array_slices.rs) | — | — |
| [binary.rs](../crates/kyna-runtime/src/binary.rs) | — | — |
| [callbacks.rs](../crates/kyna-runtime/src/callbacks.rs) | — | — |
| [coercion.rs](../crates/kyna-runtime/src/coercion.rs) | — | — |
| [collections.rs](../crates/kyna-runtime/src/collections.rs) | — | — |
| [diagnostics.rs](../crates/kyna-runtime/src/diagnostics.rs) | — | — |
| [extra_natives.rs](../crates/kyna-runtime/src/extra_natives.rs) | — | — |
| [float.rs](../crates/kyna-runtime/src/float.rs) | — | — |
| [float_rows.rs](../crates/kyna-runtime/src/float_rows.rs) | — | — |
| [futures.rs](../crates/kyna-runtime/src/futures.rs) | — | — |
| [gc.rs](../crates/kyna-runtime/src/gc.rs) | — | — |
| [host.rs](../crates/kyna-runtime/src/host.rs) | — | — |
| [integer.rs](../crates/kyna-runtime/src/integer.rs) | — | — |
| [integer_loops.rs](../crates/kyna-runtime/src/integer_loops.rs) | — | — |
| [integer_slices.rs](../crates/kyna-runtime/src/integer_slices.rs) | — | — |
| [lib.rs](../crates/kyna-runtime/src/lib.rs) | — | — |
| [primitives/client.rs](../crates/kyna-runtime/src/primitives/client.rs) | — | — |
| [primitives/conversion.rs](../crates/kyna-runtime/src/primitives/conversion.rs) | — | — |
| [primitives/crypto.rs](../crates/kyna-runtime/src/primitives/crypto.rs) | — | — |
| [primitives/database.rs](../crates/kyna-runtime/src/primitives/database.rs) | — | — |
| [primitives/dispatch.rs](../crates/kyna-runtime/src/primitives/dispatch.rs) | — | — |
| [primitives/formats.rs](../crates/kyna-runtime/src/primitives/formats.rs) | — | — |
| [primitives/gui_adapter.rs](../crates/kyna-runtime/src/primitives/gui_adapter.rs) | — | — |
| [primitives/logging.rs](../crates/kyna-runtime/src/primitives/logging.rs) | — | — |
| [primitives/responses.rs](../crates/kyna-runtime/src/primitives/responses.rs) | — | — |
| [primitives/routing.rs](../crates/kyna-runtime/src/primitives/routing.rs) | — | — |
| [primitives/science_adapter.rs](../crates/kyna-runtime/src/primitives/science_adapter.rs) | — | — |
| [text.rs](../crates/kyna-runtime/src/text.rs) | — | — |
| [text/index.rs](../crates/kyna-runtime/src/text/index.rs) | [index](../tests/units/index.rs) | [text.rs](../crates/kyna-runtime/src/text.rs) |
| [unique.rs](../crates/kyna-runtime/src/unique.rs) | — | — |
| [unwind.rs](../crates/kyna-runtime/src/unwind.rs) | — | — |
| [value.rs](../crates/kyna-runtime/src/value.rs) | — | — |

## kyna-gui

Widget state, event lifetimes and rendering

Retest kyna-gui → kyna-runtime → kyna-compiler → kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-gui`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [android_loop.rs](../crates/kyna-gui/src/android_loop.rs) | — | — |
| [dimensions.rs](../crates/kyna-gui/src/dimensions.rs) | [dimensions](../tests/units/dimensions.rs) | [lib.rs](../crates/kyna-gui/src/lib.rs) |
| [lib.rs](../crates/kyna-gui/src/lib.rs) | — | — |
| [render.rs](../crates/kyna-gui/src/render.rs) | — | — |

## kyna-science

Geometry, matrices, numerical methods and regression

Retest kyna-science → kyna-runtime → kyna-compiler → kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-science`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [geometry.rs](../crates/kyna-science/src/geometry.rs) | — | — |
| [lib.rs](../crates/kyna-science/src/lib.rs) | — | — |
| [mesh.rs](../crates/kyna-science/src/mesh.rs) | — | — |
| [regression.rs](../crates/kyna-science/src/regression.rs) | — | — |
| [regression/observations.rs](../crates/kyna-science/src/regression/observations.rs) | [observations](../tests/units/observations.rs) | [regression.rs](../crates/kyna-science/src/regression.rs) |

## kyna-services

HTTP, data formats, storage and host services

Retest kyna-services → kyna-runtime → kyna-compiler → kyna-sdk → ky

`python3 -B tests/tooling/verify_isolation.py --owner kyna-services`

| Source | Standalone test | Immediate caller |
|---|---|---|
| [database.rs](../crates/kyna-services/src/database.rs) | — | — |
| [formats.rs](../crates/kyna-services/src/formats.rs) | — | — |
| [formats/decode.rs](../crates/kyna-services/src/formats/decode.rs) | — | — |
| [lib.rs](../crates/kyna-services/src/lib.rs) | — | — |
| [network.rs](../crates/kyna-services/src/network.rs) | — | — |
| [server.rs](../crates/kyna-services/src/server.rs) | — | — |
| [server/body.rs](../crates/kyna-services/src/server/body.rs) | — | — |
| [server/buffered.rs](../crates/kyna-services/src/server/buffered.rs) | — | — |
| [server/checksum.rs](../crates/kyna-services/src/server/checksum.rs) | — | — |
| [server/pending.rs](../crates/kyna-services/src/server/pending.rs) | — | — |
| [server/response.rs](../crates/kyna-services/src/server/response.rs) | — | — |
| [server/workers.rs](../crates/kyna-services/src/server/workers.rs) | — | — |
| [server/workers/connections.rs](../crates/kyna-services/src/server/workers/connections.rs) | — | — |
| [sqlite.rs](../crates/kyna-services/src/sqlite.rs) | — | — |
| [static_files.rs](../crates/kyna-services/src/static_files.rs) | — | — |
| [static_files/media_type.rs](../crates/kyna-services/src/static_files/media_type.rs) | [media_type](../tests/units/media_type.rs) | [static_files.rs](../crates/kyna-services/src/static_files.rs) |
