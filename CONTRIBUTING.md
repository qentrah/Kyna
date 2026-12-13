# Contributing to Kyna

## People

Kyna is maintained by [Ahmed Mansour](https://github.com/Up-to-code).

[Cursor](https://cursor.com), [Cursor Cloud](https://cursor.com/agents), and [OpenAI Codex](https://openai.com/codex) pair on the public repository. Ahmed reviews and merges.

## Before you start

For language changes, read the [language specification](docs/language-spec.md) and [architecture guide](docs/architecture.md). For security issues, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

Read [rules.json](rules.json) to choose the crate, directory and tests for a change. The [architecture guide](docs/architecture.md) shows how to extend the language and run isolated snippets.

## Local workflow

The workspace tests run live PostgreSQL queries. Provide a dedicated test database via `KYNA_TEST_DATABASE_URL` or run as a non-root user with Python 3 and the PostgreSQL tools `initdb` and `pg_ctl` on PATH. Without a URL the helper creates and removes a temporary cluster. Unix uses a private socket and Windows uses a loopback port with a generated password. Build the CLI before running extension tests or set `KYNA_TEST_CLI` to its absolute path.

See the [issue and verification checklist](docs/issue-checklist.md).

```sh
python3 tests/tooling/verify_architecture.py
cargo build --locked -p ky
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
git diff --check
```

Use `make format` when changing Rust and keep public interfaces in the narrowest domain layer that owns them. Add a focused characterization or regression test for behavior changes. Keep `.kyna` examples small and runnable with the checked-in CLI.

## Pull requests

Describe the user-visible behavior, the tests you ran, and any compatibility or diagnostic-code changes. Keep commits focused; do not commit build directories, generated archives, VSIX files, credentials, or API keys. Pull requests must pass the Linux, macOS, and Windows CI matrix before merge.

## Code review expectations

Reviewers look for stable source spans, deterministic diagnostics, capability boundaries, correct ownership/GC roots, and no reverse dependency from a lower architecture layer to a higher one. New warnings should include a stable code and a test for both the diagnostic and exit status.
