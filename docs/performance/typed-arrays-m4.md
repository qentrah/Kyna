# Type checking and floating-point updates on Apple M4

This run compares Kyna `91518df` with `0b201ec`. The editor project and game
assets remain separate. The workloads exercise generated programs, record
layouts, typed functions and repeated numeric updates. They do not measure
rendering, a complete game frame or end-to-end application builds.

## Results

Median milliseconds from 13 alternating pairs after three warmup pairs.
macOS arm64, Apple M4, Rust 1.98.1 and Node 24.17.0.
[Raw samples](typed-arrays-m4.json) retain nanoseconds in execution order for
each variant. A win means a lower time in the corresponding pair.

| Workload | Before (ms) | After (ms) | Change in time | Wins |
| --- | ---: | ---: | ---: | ---: |
| Check 2,500 unique records | 14.647 | 1.590 | −89.1% | 13/13 |
| Check 2,500 copies of one record layout | 1.530 | 1.545 | +0.9% | 5/13 |
| Check 2,000 interfaces and matching objects | 10.457 | 2.378 | −77.3% | 13/13 |
| Check 1,500 distinct function signatures | 2.654 | 1.990 | −25.0% | 13/13 |
| Native float updates, whole process | 28.930 | 21.217 | −26.7% | 13/13 |
| WebAssembly float updates, one export call | 44.022 | 34.421 | −21.8% | 13/13 |

A repeated layout already matched the first entry in the old table. Its
median increased about 15 microseconds with mixed results across pairs.
Treat this as an observed cost on one device. Avoid extrapolating these
figures to other programs. Native time includes startup and output. The
WebAssembly timer excludes compilation and instantiation. Compare the two
versions within each row.

## Design and tradeoffs

- [#91](https://github.com/qentrah/Kyna/issues/91) exposed repeated scans of all prior record layouts. The checker now uses compact IDs, scans tiny tables directly and adds a hash index at 16 entries on demand. The threshold is a tuning choice. Index keys share immutable data with the table. Equality compares full keys even if hashes collide. Named interfaces retain distinct IDs and lookup returns the first equal layout. This draws on [Filliâtre and Conchon on hash-consing](https://usr.lmf.cnrs.fr/~jcf/publis/hash-consing2.pdf).
- The first trial indexed records alone. Function-heavy code became slower. Applying the same table to signatures and removing unnecessary declaration tracking for interfaces with no parents brought this workload below the baseline. The repeated-layout control stayed close to baseline.
- Typed float stores update a matching payload directly. If a dynamic alias replaced the slot, assignment drops the old value and installs a new float. Bounds checks, read type checks, operation order and full floating-point precision remain intact. The emitter borrows eligible local handles only during non-mutating expressions. The approach uses specialization principles from [Bolz, Diekmann and Tratt](https://kclpure.kcl.ac.uk/portal/en/publications/storage-strategies-for-collections-in-dynamically-typed-languages/) while keeping Kyna's tagged array storage.
- [#88](https://github.com/qentrah/Kyna/issues/88) protects inherited contracts. The [Go specification on embedded interfaces](https://go.dev/ref/spec#Embedded_interfaces) informed the matching-signature rule. Kyna also checks inherited fields and optionality. [Array documentation](../arrays.md) covers source spans and contextual element typing.

## Reproduction

Use a CLI from each revision, a Rust toolchain with the wasm32-unknown-unknown
target, and Node 24. The driver generates identical inputs for both CLIs.
The [update kernel](../../tools/benchmark/typed_arrays/updates.ky) makes
2,000 passes over 4,096 floats. It checks the final sum of all cells against
2,072,320. Both runtimes include initialization and the checksum.

```sh
node tools/benchmark/typed_arrays/compare.mjs "$OLD_KY" "$NEW_KY"
```

Without checker executables the driver measures full `ky check` processes.
For the table above, compile [check.rs](../../tools/benchmark/typed_arrays/check.rs)
against each revision's optimized kyna_compiler library, then supply those
two executables as additional arguments. Each executable reads its source
before timing, warms up once, then returns mean nanoseconds for three checks.
The recorded run used rustc optimization level 3 on both compiler libraries
and harnesses with the same Cargo-built support dependencies. For example,
set DEPS to the dependency directory for a revision and RLIB to that revision's
compiler library.

```sh
rustc --edition=2021 -Copt-level=3 tools/benchmark/typed_arrays/check.rs \
  -L "dependency=$DEPS" --extern "kyna_compiler=$RLIB" -o "$CHECKER"
node tools/benchmark/typed_arrays/compare.mjs "$OLD_KY" "$NEW_KY" "$OLD_CHECK" "$NEW_CHECK"
```

Run `cargo test --locked -p ky --test actor_types --test array_diagnostics`
for native execution, the REPL, compact type assignments, array aliases and
diagnostic ranges. The compiler unit suite also forces hash collisions.
