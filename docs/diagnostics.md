# Diagnostics

Diagnostics carry severity, a stable code, message, byte-accurate primary `SourceSpan`, secondary labels, notes, help, and runtime-frame storage. The lexer and parser recover at statement and declaration boundaries and can report multiple independent mistakes. Invalid trees are not analyzed or executed.

Text output prints the source line and an underline. `--diagnostic-format json` emits schema version 1 with the same code, severity, file, and range data; this is the contract used by the VS Code extension. Errors produce exit status `1`, warnings do not prevent checking or execution, and CLI usage or module/file resolution failures produce status `2`.

## Return type errors

For [KSEM1507](https://github.com/qentrah/Kyna/issues/92), the primary range
selects the incompatible value. In `fn testError(): int { return false; }`,
the JSON range covers `false` from column 30 up to, but excluding, column 35.
If a nested array element is the problem, Kyna selects that element. A missing
value still points to `return`. Imported files retain both ends of the range
even when the returned expression spans lines.

## Best-practice warnings

The retired C++ checker implemented the warnings below. All seven codes are
reserved in the current Rust toolchain (`ky 1.0.16`). No `ky check` mode or
diagnostic format enables them.

| Reserved code | Former warning |
|---|---|
| `K2601` | A fallible network, filesystem, JSON, or database operation is outside a protecting `try` block. |
| `K2602` | An empty `catch` block silently hides a failure. |
| `K2603` | A literal network URL uses unencrypted `http://`. |
| `K2604` | A host shell command requires trusted input. |
| `K2605` | The result of a value-producing operation is ignored. |
| `K2606` | `fetch` relies on the default timeout. |
| `K2610` | SQL text is dynamic instead of using constant SQL and bound parameters. |

```sh
printf '%s\n' 'const thing = fetch("http://example.com");' | ky check - --diagnostic-format json
```

This command exits with status `0` and writes nothing to stdout or stderr.
`ky check` validates the source without executing `fetch` or making a network
request. Passing an integer URL triggers the active type check.

```sh
printf '%s\n' 'const thing = fetch(1);' | ky check - --diagnostic-format json
```

This command exits with status `1` and writes one JSON diagnostic to stderr,
with severity `error`, code `KSEM1205`, and message `expected str, found int`.

## Diagnostic codes

Runtime families include `KNET2001` for phase-specific network failures, `KDB2001` for PostgreSQL failures with SQLSTATE/native causes, `KRT2001`–`KRT2004` for member access, `KRT2101`–`KRT2105` for array/object indexing, and `KRT2200`–`KRT2204` for numeric operations. For example, `KRT2201` covers division/remainder by zero, `KRT2202` covers non-integer remainder operands, and `KRT2204` covers checked integer overflow. Runtime diagnostics include source mappings and call frames.

Semantic declaration and call validation uses `KSEM1101`–`KSEM1104` for duplicate declarations, bindings, declaration conflicts, and parameters. [`KSEM1105`](language-spec.md#bindings-and-types) marks an implicit function local that conflicts with a later module binding. The related location points to the module declaration. `KSEM1201` reports an argument-count mismatch and `KSEM1202` points at the exact argument whose type is incompatible. Semantic null and index misuse uses `KSEM2401`–`KSEM2403` before execution when the type is known.

`KSEM1203` rejects calls on statically non-callable values. The VM uses `KVM2010` when a dynamically typed value is not callable and `KVM2011` when an indirect function call supplies the wrong number of arguments.

Loop-control validation uses `KSEM1301` for `break`/`continue` outside a loop, `KSEM1302` for an unknown target label, `KSEM1303` for an ambiguous duplicate active label, and `KSEM1304` for a non-boolean loop condition.

Match validation uses `KSEM1401` for a non-exhaustive expression, `KSEM1402` for an arm after a wildcard or a wildcard after both literals of a `bool` subject, `KSEM1403` for duplicate literal patterns, and `KSEM1404` for a pattern incompatible with the subject type.

These diagnostics are emitted by the compiler rather than reconstructed by editor tooling, so CLI text, CLI JSON, and VS Code agree on the rule and source span.

Additional checked-contract codes:

| Code | Meaning |
|---|---|
| KSEM1305–KSEM1307 | nonconstant, duplicate, or incompatible switch case |
| KSEM1501 | recursive type alias |
| KSEM1502 | invalid generic argument count |
| KSEM1503 | recursive function requires a return annotation |
| KSEM1504 | type used as a runtime value, or value exported as a type |
| KSYN1301–KSYN1302 | duplicate default or a case following default |
| KSEM1308–KSEM1309 | the same violations in directly supplied syntax trees |
| KSEM1507 | incompatible function return type |
| KSEM1604 | numeric literal outside its representable range |
| KSEM1505 | incompatible binding or assignment |
| KSEM1506 | unknown parent interface, conflicting inherited members or an incompatible structural contract |
| KSEM1601–KSEM1603 | incompatible logical, ordered comparison, or remainder operand |
| KCLI1001 | invalid CLI usage (exit 2) |
| KNATIVE1001 | native module loading/registration failed (exit 2) |
| KNATIVE1002–KNATIVE1004 | native arity, argument, or result contract failure |
| KNATIVE1005 | native implementation exception |
| KNATIVE1006–KNATIVE1007 | resource or callback lifetime/runtime/thread failure |
| KPACKAGE1005 | unsafe, oversized, or malformed native artifact |
| KBUILD1001 | invalid or occupied application output path |
| KBUILD1002 | unavailable, duplicate, or invalid dependency |
| KBUILD1003 | entry, staging, or filesystem failure |
| KBUILD1004 | native build tool could not start |
| KBUILD1005 | native configuration or compilation failed |

The extension routes imported-file diagnostics to their source URI, preserves
related locations, converts byte offsets to UTF-16 editor ranges, discards
superseded checks, and retains previous findings when the CLI fails or returns
malformed JSON. Unsaved entry text is checked through stdin. Unsaved imported
files use bounded temporary source overlays. Checks containing overlays bypass
persistent export-cache reads and writes, preserving the disk contract cache.

Repository generation uses `KPROJECT1001` for invalid names/remotes or existing directories, `KPROJECT1002` for Git/GitHub CLI failures, and `KPROJECT1003` for file writes. These use exit status 2 and the existing JSON diagnostic schema.

## Identifier type queries

Use `ky check main.kyna --types` for [compiler-resolved identifier hover](https://github.com/qentrah/Kyna/issues/64). On success, stdout contains a `kyna.types/v1` JSON object. Each entry in `identifiers` gives the use's `start` and `end`, its checked `type`, its binding `kind` and a `declaration` with the defining file, byte range, line and column. Byte ranges are zero-based, UTF-8 and end-exclusive. Lines and columns start at one. The CLI returns entry-file identifiers, including references to declarations in dependencies. Existing `--source-name`, `--source-overlay` and `--diagnostic-format json` options also work with this flag.

Rust callers can use `ModuleProgram::check_with_types` once and query `program.type_at(path, byte_offset)` repeatedly, including within loaded modules. Regular checks and builds leave the optional index empty. Source expressions with errors continue to return the usual checker diagnostic.
