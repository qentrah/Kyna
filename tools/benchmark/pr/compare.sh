#!/usr/bin/env bash
# Run from the repository root. The base snapshot lives only for this invocation.
set -euo pipefail
base=$(git rev-parse --verify "${1:-origin/main}^{commit}")
if ! git diff --quiet HEAD -- crates Cargo.toml Cargo.lock tools/benchmark; then
    echo "Commit compiler and benchmark changes before measuring." >&2
    exit 1
fi
out=target/pr-comparison
mkdir -p target
snapshot=$(mktemp -d "$PWD/target/pr-base.XXXXXXXX")
trap 'rm -rf "$snapshot"' EXIT
git archive "$base" | tar -xf - -C "$snapshot"
export CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR="$snapshot/target"
(cd "$snapshot" && cargo build --release --locked -p ky --bin ky)
before="$CARGO_TARGET_DIR/release/ky"
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release --locked -p ky --bin ky
set --
if [[ -n "${KYNA_LABS:-}" ]]; then
    set -- --labs "$KYNA_LABS"
fi
python3 -B tools/benchmark/pr/run.py "$@" "$base" "$before" "$CARGO_TARGET_DIR/release/ky" "$out"
python3 -B tools/benchmark/pr/report.py "$out" --gate
