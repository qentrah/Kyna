# Compiler architecture

Both the CLI and Rust clients call the same SDK. The SDK resolves source modules, project dependencies and editor overlays. The compiler parses source and checks its types, then creates a checked program with resolved declarations, operations, and source locations.

The backend translates the program to Rust. A core program builds with rustc and the embedded Kyna runtime. A program using GUI, scientific computing or host services builds through Cargo with the corresponding Rust crates. The resulting executable starts directly on the target operating system. The REPL evaluates checked operations in a persistent session and retains bindings and captures across submissions.

An optional [WebAssembly library target](webassembly.md) exposes selected scalar functions through the same checked backend.

Use `ky tokens` to inspect the lexer output, `ky ast` to list source declarations, `ky hir` to see the compiler's resolved operations and `ky mir` to inspect generated Rust MIR. The module-aware SDK and CLI remap diagnostics to the source module.

## How to isolate a change

Open the [interactive change map](isolation.html) locally or in T3. Select a crate to see the order for testing its callers. **Try a dependency** checks a proposed direct Cargo relationship against [rules.json](../rules.json) without changing the repository.

Use the same approach at any scale. Give each capability a single owner. Define the inputs, outputs, error behavior and state lifetime at its boundary. Keep implementation details private. Test the owner with controlled inputs, then exercise its public interface from the nearest consumer. Follow callers in reverse dependency order until reaching a public entry point. An independent sibling should continue to build and pass its tests without the edited owner.

For example, a change to HTTP body parsing starts in the services crate. Reproduce any incorrect byte count in a service test. Verify the runtime adapter through a Kyna request handler and test a compiled application. The GUI and science crates should need no changes. An HTTP server that needs to notify a window can return data to the caller, which can update the GUI. A dependency from services to GUI would break standalone use.

### What the checks cover

| Check | Evidence |
|---|---|
| `python3 -B tests/tooling/verify_isolation.py --owner kyna-services --plan` | Validates the declared graph and prints the owner and all callers without building. |
| `python3 -B tests/tooling/verify_isolation.py --owner kyna-services` | Runs that plan, stopping at the first failed package. Substitute any of the seven package names. |
| `python3 -B tests/tooling/verify_isolation.py` | Runs each host in a temporary workspace without sibling sources. Tests the runtime with the three host sources available, without the compiler, SDK or CLI, across four feature combinations. |
| `python3 -B tests/tooling/test_isolation.py` | Simulates missing edges, skipped layers, changed feature gates and path substitutions in memory. Rejects stale map data. |

Run `cargo fetch --locked` first on a cold checkout. Isolated package tests use Cargo offline. The compiler, SDK and CLI use package-scoped tests in the real workspace because their build scripts and fixtures require the host sources, templates or installer assets. The compiler packages host files for generated applications. These packaging inputs also count when finding consumers.

The graph cannot prove semantic compatibility. Validate callers outside Cargo, such as editor integrations, public SDK consumers and Wasm hosts. The live database test needs a separate PostgreSQL instance. Run the full [PR comparison](../tools/benchmark/pr/README.md) after focused checks.

## Finding the smallest useful change

The [agent map](agent-map.md) covers every tracked area and lists Rust sources by owner. The interactive [change map](isolation.html) shows the registered contracts. Start with the behavior and follow the code from the caller to the decision. For a wrong HTTP content type, check the response headers, follow the static file lookup into `media_type::for_key`, test the extension mapping, then verify headers from a real request. Filesystem traversal and HTTP scheduling stay outside that decision.

Run `python3 -B tests/tooling/agent_map.py --json` for a machine-readable catalog of tracked paths, owners, checks and candidate declarations. Add `--owner kyna-services` to narrow it. Use `--file` for a single file or pass a query such as `"feature matrix"`. Use `--limit 5` to cap search results. Use `--references text_range` to inspect exact identifier occurrences in tracked code, including tests. These may include comments, strings or unrelated declarations.

Search builds sparse TF-IDF vectors in memory. It splits identifiers, weights names and contract text, and ranks by exact declaration match, distinct query terms matched, then cosine similarity. Scores depend on the selected corpus. It reads local working copies of tracked code. Other assets contribute path terms only. No embedding model, network or stored index is needed. Match quality depends on shared vocabulary. Declarations are heuristic, can miss macros or multiline signatures, and do not prove call relationships. Only the package plan uses the checked dependency graph. Verify real call sites before editing.

The agent map check rejects unowned areas, ambiguous prefixes, stale source listings and growth beyond the source limits in [rules.json](../rules.json). The project uses 400 lines as a review limit for new Rust source files and a decreasing ceiling for existing larger files. Keep decisions cohesive. File length alone cannot measure module depth.

## Inside a crate

Start with one decision you might want to replace. Write down what must stay true for its caller. Put the decision behind a private function, pass it only the data it needs and keep the caller responsible for connecting the pieces. Repeat at the next level only when another decision varies independently. A function with three closely related helpers can remain one unit.

For example, the runtime receives a Kyna string and signed indices. The text adapter owns Kyna values and errors. Its private indexing module knows how to walk UTF-8. It returns a byte range or `None`. An alternate search algorithm can replace that module without changing value conversion, the compiler or the SDK. Both embedded programs and the interactive runtime include the same source.

| Unit | Fixed behavior | Parent integration |
|---|---|---|
| [index](../tests/units/index.rs) | Signed scalar bounds, combining marks, invalid ranges and extreme coordinates | Runtime text operations and emitted programs |
| [origin](../tests/units/origin.rs) | Sorted, nonempty token table, exclusive end offsets and module boundaries | SDK source map and public diagnostics |
| [punctuation](../tests/units/punctuation.rs) | Longest match, UTF-8 byte width and rejection | Compiler lexer and parser |
| [arguments](../tests/units/arguments.rs) | Preserve flag values and their order as the command moves | CLI argument parser |
| [dimensions](../tests/units/dimensions.rs) | Reject invalid sizes before conversion | GUI window creation |
| [observations](../tests/units/observations.rs) | Reject empty, ragged, oversized or nonfinite features | Regression training and prediction |
| [media_type](../tests/units/media_type.rs) | Case-insensitive final extension and binary fallback | Static file response headers |

### Replace one implementation

1. Select a piece in the [map](isolation.html). Run the existing contract first. Each standalone build copies the implementation and its external contract to a fresh directory and uses Rust with the standard library. With `--unit`, only the selected source, its contract, the measurement helper, the checker and `rules.json` are required. A trusted `--replace` file can stand in for a missing original. Save focused timings outside the shared report. Omitting `--unit` audits the entire registry, including each parent. The unit compiles without Cargo. The checker reads Rust dependency files for both the test build and the benchmark build, rejecting undeclared source files and compile-time environment inputs. This checks build independence. It does not sandbox untrusted code or prove the absence of I/O.
2. Copy the implementation to a scratch file. Change only that file. Keep the tests unchanged and run both commands below. For a bug fix, first add a test that fails on the old version. For a new contract, migrate the parent separately.
3. If the candidate passes, compare repeated runs on the same idle machine. Inspect each workload, including the slowest and the common case. If a local win comes with a slowdown elsewhere, investigate and test representative end-to-end workloads before adopting it.
4. Once adopted, refresh measurements and the map as described in [AGENTS.md](../AGENTS.md). Retest the owner, its consumers, then the workspace and full PR suite. A failure in the isolated test points to the decision. A failure only after composition suggests checking the parent's conversions, feature configuration and packaging first.

```sh
python3 -B tests/tooling/verify_units.py --unit index --bench
python3 -B tests/tooling/verify_units.py --unit index --replace /tmp/candidate.rs --bench
python3 -B tests/tooling/verify_isolation.py --owner kyna-runtime
```

The [raw samples](performance/units.json) use optimized Rust with one discarded process and nine measured processes. Each process checks its aggregate result and reports elapsed nanoseconds divided by iterations. The chart shows the median. It includes loop overhead and, for arguments, restoring the input order. Prefix and suffix use opposite directions to reach the same position in 8,192 mixed scalars. A short range uses four scalars. These are component costs. To estimate application impact, measure call frequency and confirm with a profile of the application.

Each of the seven crates now has a standalone example. The map lists registered decisions only. It cannot infer every function call, external client or dynamic dependency. CI checks the registry, file limits, standalone builds, measurement fingerprints and package relationships. Reviewers still check that each parent calls the intended implementation and that its tests cover the public behavior.

### Research behind the rules

- [Parnas, 1972](https://cse.hkust.edu.hk/~charlesz/comp610/paper/p1053-parnas.pdf) explains how hiding a changeable design decision limits what its callers need to know. Group code by what changes together.
- [Baldwin, MacCormack and Rusnak, 2014](https://www.hbs.edu/ris/Publication%20Files/13-093_3011858c-cd52-494b-b58b-f46af7331e85.pdf) study direct and indirect dependencies. Use reachability to select consumers for retesting and look for cycles that tie separate decisions together.
- [Kalibera and Jones, 2013](https://kar.kent.ac.uk/33611/) explain why variation between runs matters. Repeat across processes and keep the samples. When results are close, vary build order and repeat builds before drawing conclusions.

The 120-line limit for registered units, sample counts and PR review band are Kyna maintenance choices. They are not universal thresholds from those papers.

### Checking feature selection and measurements

Cargo dependency names alone cannot show which hosts will compile. The `workspaceFeatures` section in [rules.json](../rules.json) records the CLI’s direct SDK features, default-feature behavior on local edges and the feature forwarding chain. The runtime’s `optionalHosts` table still owns the final mapping to host dependencies. Run `python3 -B tests/tooling/verify_isolation.py --owner kyna-compiler --plan` to check the declarations without compiling.

The map recomputes each displayed median from nine finite, positive samples and checks the stored median and positive iteration count. These checks catch incomplete or inconsistent reports. The comparison between revisions still uses the separate PR benchmark suite.

### Checking the compiler’s packaged sources

After building the release CLI, run `python3 -B tests/tooling/verify_host_exports.py target/release/ky` (use `ky.exe` on Windows). The verifier exports four fresh GUI projects outside the checkout. All three host crates travel with every project as optional local dependencies. Only the hosts requested by each program should be enabled. The check compares each packaged manifest and source file byte for byte with the tracked working copy. A stale file can mean the CLI needs rebuilding. An unexpected file can mean the source directory contains an untracked file that would ship with the compiler. Inspect it before publishing.
