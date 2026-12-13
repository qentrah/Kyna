# Writing for Kyna

Write for someone who has the repository open and wants to get one thing working. Start with the task, show the smallest working example and tell the reader how to recognize success.

## Choose where the change belongs

| If the reader needs to… | Write it in… |
| --- | --- |
| Install Kyna, run a first program or find a guide | [README](../README.md) |
| Learn syntax, types or error behavior | [Language specification](language-spec.md) or [type guide](type-system.md) |
| Follow a workflow | A task guide in `docs/` with a runnable example |
| Evaluate a performance claim | A report in `docs/performance/` with the workload and raw results |
| Change the compiler or run tests | [Architecture](architecture.md), [testing](testing.md) or [contributing](../CONTRIBUTING.md) |

Keep one authoritative explanation per topic. Link to that explanation wherever readers need more detail. Keep the README short enough to scan from installation to the first run.

## Write instructions people can run

- Use sentence case for headings. Name the action or question the section answers.
- State prerequisites, working directory and required files before the commands. Say when a command starts a server, changes files or needs another terminal. Explain how to stop long-running commands.
- Put commands and expected output in separate blocks. Omit shell prompts. Label code fences with the language and keep file names, flags and diagnostic codes exact.
- Prefer a checked-in example. If you repeat a snippet, keep it in sync with that file. Show realistic types and error handling. Mark partial snippets and experimental features clearly.
- Explain what the reader can observe. For example, “Run `ky check` in the project directory. A successful check exits with status 0.”
- Use descriptive links and relative paths for repository files. Give images useful alternative text. Keep essential results available as text even when a chart or video is present.

## Report performance precisely

Name the workload, hardware, revisions, measurement unit and statistic. Identify whether lower or higher is better. Explain whether timings include compilation, startup, data loading and I/O. Link the benchmark runner and raw samples.

Compare equivalent inputs and verify outputs. Include slower results and relevant controls. Distinguish a measurement on one machine from a general claim about the language. A documentation-only change cannot establish a compiler speedup.

## When you shorten the README

The [text](../tools/benchmark/compare_text.py) and [collection](../tools/benchmark/compare_collections.py) benchmarks use the root README as input. For nonempty documents shorter than 4,808 Unicode scalars, the text benchmark repeats the input before timing fixed-offset slices. Search, whole-document operations and collection tests still use the original text. Keep the README as short as the reader needs. Use the same input for both compilers when comparing performance.

## Before opening a pull request

1. Run `python3 -B tests/tooling/verify_readme.py target/release/ky` after building the release CLI and installing Node.js and the Rust `wasm32-unknown-unknown` target. Follow the instructions in a clean directory with the documented CLI. Verify the output, file names and exit status. State which platforms you tested.
2. Check relative links, section anchors, paths and image previews. Preserve existing heading links when possible.
3. Compare numbers against their source reports, including units and rounding. Remove unsupported claims.
4. Read the rendered Markdown at a narrow width. Shorten wide tables and move optional details to guides.
5. Review the diff for unrelated changes, personal paths, credentials and stale version references. Run `git diff --check`.
