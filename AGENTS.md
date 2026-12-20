# Kyna development

For README and documentation changes, follow the [writing guide](docs/writing-guide.md). Run the examples, check relative links and trace measurements to the original reports before publishing.

The workspace manifest lists the crates. Keep implementation in the crate that owns the behavior.

- `crates/ky` owns command-line arguments, projects, dependency management and the terminal.
- `crates/kyna-sdk` exposes checking, module resolution, building and execution to Rust callers.
- `crates/kyna-compiler` parses and checks source, emits native programs and evaluates interactive submissions.
- `crates/kyna-runtime` implements Kyna values and operations for generated programs.
- `crates/kyna-gui`, `kyna-science` and `kyna-services` supply the GUI, scientific and host APIs.

Keep diagnostics stable and include relevant source spans. When adding a builtin, update its frontend signature and the matching runtime implementation, and exercise it through the public SDK or CLI. Check interactive behavior when a change affects the evaluator.

Run `cargo fmt --all --check`, `cargo test --workspace --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings -D clippy::todo -D clippy::unimplemented -D clippy::dbg_macro`. The CLI and external SDK consumer tests exercise the public entry points. Record representative measurements for compiler infrastructure changes.

The release workflows stage Cargo-built artifacts. Keep the npm installer, shell installer and PowerShell installer on the same native archives and SHA-256 checksums.

## Type safety and code quality

Apply `codeQuality` in [rules.json](rules.json) at every level. Before submitting a change, check these points.

- Give public functions and shared data clear types. Prefer named records, enums, generics and typed collections. Local inference is fine when it preserves a concrete type. Handle nullable values explicitly.
- Keep `any` at documented integration points. Validate external values before use and pass typed data to the core. Never introduce a cast, fallback, warning suppression or `any` just to satisfy the compiler. Preserve tests and examples that intentionally exercise dynamic behavior.
- Check bounds and narrowing conversions. Propagate errors with source context. Avoid unchecked unwraps on external input, silent error handling, placeholder implementations, debug macros and dead branches. Keep necessary unsafe Rust in a small audited adapter with a documented safety invariant. Standalone decisions must compile with unsafe code forbidden.
- Name the behavior, keep dependencies explicit and remove duplication when the same decision is repeated. Annotate new Python interfaces. Document non-obvious JavaScript shapes and validate external input. Add tests for correct, malformed and missing values at the owning interface.
- After building the CLI run `python3 -B tests/tooling/verify_code_quality.py target/debug/ky` and `python3 -B tests/tooling/verify_type_contracts.py target/debug/ky`. The template check uses the Kyna lexer. Each permitted dynamic signature needs an exact file, signature and reason in `codeQuality.templateAnyExceptions`. Remove resolved exceptions. An exception never covers the function body.

## Locate the decision before editing

Read the [agent map](docs/agent-map.md) and [machine-readable rules](rules.json). Apply the deep module review recursively to every area, including the editor, tooling, templates, packaging and tests. Start with the user-visible behavior. Follow its caller into the owning module. Stop when the next split would expose private details or add a forwarding layer without hiding a separate decision.

```sh
python3 -B tests/tooling/agent_map.py "unicode scalar range"
python3 -B tests/tooling/agent_map.py --references text_range
python3 -B tests/tooling/agent_map.py --file crates/kyna-runtime/src/text/index.rs --json
python3 -B tests/tooling/agent_map.py --owner kyna-compiler --json
```

1. Confirm search matches against the actual code. Name the decision, caller, existing tests and measurable outcome. Use the listed owner and consumer checks. A missing standalone test is a coverage gap to consider when changing that decision.
2. Prefer direct calls for local logic. Use a temporary real dependency for a local integration. Keep external transports behind an interface when there are real alternatives. Keep state where its lifetime is owned. Do not introduce a new crate or trait just to shorten a file.
3. Stage new paths for discovery. Regenerate the tracked guide with `python3 -B tests/tooling/agent_map.py --write`. Run `python3 -B tests/tooling/agent_map.py --check` and `python3 -B tests/tooling/test_agent_map.py`. Keep generated symbol indexes local. Do not upload source for search.
4. Rust files in crate source directories have a 400-line limit by default. The lower adapter and standalone limits still apply. Files already above the default cannot grow. Lower their recorded ceilings when shrinking them and delete the exception when the file reaches the default. Extract a cohesive responsibility before reaching the limit. Do not compress formatting or raise a ceiling to pass CI.

## Isolation rules for every change

1. Read [rules.json](rules.json) and the [change map](docs/isolation.html). Name the owning crate and its public contract before editing. Run `python3 -B tests/tooling/verify_isolation.py --owner kyna-services --plan` with the actual crate name. Inspect direct callers, transitive consumers, generated code and persisted data. Include non-Cargo clients such as the editor and Wasm hosts in the plan.
2. Reproduce the defect in the owner first. Add a focused regression test for the old behavior and a test through the nearest public consumer. For a behavior-preserving extraction, capture the existing output before moving code. Keep fixtures deterministic and local to the owner. Use temporary storage and loopback or fake I/O by default.
3. Keep changes inside the owner. Use only declared public APIs across crates. Never read a sibling's private sources, import an implementation through a relative path, enable a host by default, add a reverse dependency or share mutable state to bypass an interface. Only the compiler packaging step may embed the listed host inputs. Keep each runtime adapter focused and at most 300 lines.
4. Separate moving code from changing its behavior. When a public contract must change, add a compatible entry point first, migrate every known caller and test both paths before separately removing the old one. Preserve diagnostic codes, spans, ABI, observable ordering and serialized formats unless the task explicitly changes them. No unrelated cleanup or edits to another agent's changes.
5. Run `python3 -B tests/tooling/verify_isolation.py --owner CRATE` for each owner. Stop at the first failing boundary, reduce the failure to a test and fix it there. Run the workspace, formatting, Clippy, isolation and PR benchmarks after the focused checks. Verify new host operations in the REPL and compiled applications. Report what was tested, what failed and any unsupported environment.
6. Never silence a failing test, widen a threshold or edit the dependency allowlist to make a change pass. If the architecture itself must change, document the reason, alternatives, compatibility impact and rollout in [architecture.md](docs/architecture.md). Change the rules, tests and map together. Regenerate the map with `python3 -B tests/tooling/isolation_map.py` and run `python3 -B tests/tooling/test_isolation.py`.

## Record language gaps when building with Kyna

For each feature, identify which pieces run in Kyna and which rely on another language or runtime. Check the current SDK, CLI, standard library, and runnable examples for a native solution. Verify the limitation with a minimal example or the responsible implementation. Document the working alternative and why it was used.

Search open and closed issues in qentrah/Kyna before filing. Link an existing issue when it covers the gap. For a new verified gap, file a focused GitHub issue with the observed behavior, proposed API or improvement, and an acceptance test. Keep credentials, private data, and local machine paths out of public reports. Record issue links alongside the feature documentation.

## Every pull request

- Fetch the target branch and run the complete [PR comparison](tools/benchmark/pr/README.md) against its current tip. Use the previous merged version, identical inputs and isolated release builds. Include the trusted adjacent Kyna Labs fixtures when available. Run any additional feature-specific benchmark and explain missing baseline support for new APIs.
- Check the architecture rules with `python3 -B tests/tooling/verify_isolation.py`. Keep benchmark orchestration, measurements and presentation out of production crates.
- Review individual regressions, rerun noisy changes, investigate and fix confirmed regressions before merging. Preserve evidence for slower workloads. Refresh results after implementation or base changes.
- Commit the report and both PNGs under `docs/performance/pr/<comparison-name>/`. Embed both images in the PR body, link the raw samples and table, identify the measured commits and describe limitations. Use the opened PR number or a stable branch slug. Do not publish private paths or secrets.

## Inside a crate

- Apply [the same boundary at every level](docs/architecture.md#inside-a-crate). Name the decision that can change, its parent, inputs, output, error cases and state owner. Keep related helpers together. Use private Rust modules by default. Introduce a package only for an independent dependency, distribution or build boundary.
- A replaceable calculation receives data from its parent. Keep I/O, environment access, scheduling, global state and public type conversion in the caller. No sibling internals, hidden callbacks, duplicate algorithms, production test switches or new public exports for testing.
- Register each standalone decision in `rules.json` under `isolatedUnits`. Keep each registered implementation within `maxUnitLines` (120). Add `tests/units/NAME.rs` with normal and edge cases, an independent oracle or fixed expected values, and a checked benchmark. Tests belong to the boundary and must survive replacement. Use a parent integration test to prove the real path uses it.
- Before replacing a unit run `python3 -B tests/tooling/verify_units.py --unit NAME --bench`. Repeat with `--replace PATH` on a trusted candidate. Keep contract, workload and measurement method fixed. Inspect slower cases and variance. Separate extractions from optimizations. Never waive a failure to admit a replacement.
- After changing a registered implementation, contract or measurement helper, regenerate `python3 -B tests/tooling/verify_units.py --bench --output docs/performance/units.json`, then `python3 -B tests/tooling/isolation_map.py`. Run the owner plan, consumer tests and full PR comparison above. Record coverage gaps. A local timing alone cannot establish an application speedup.
