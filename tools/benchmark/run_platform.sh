#!/bin/sh
# Run the measured suites sequentially so they do not compete for CPU.
set -eu
cd "$(dirname "$0")/../.."
out=${1:-build-benchmark/platform}
mkdir -p "$out"
unset KYNA_DIAGNOSTIC_FORMAT KYNA_PRECOMPILE_RUNTIME
cargo build --locked --release -p ky
python3 tests/tooling/verify_architecture.py
python3 tools/benchmark/platform/measure.py --rounds 9 --output "$out/platform.json"
set -- --zig "${ZIG:-zig}"
if [ -n "${ZIG_TARGET:-}" ]; then
    set -- "$@" --zig-target "$ZIG_TARGET"
fi
python3 tools/benchmark/arithmetic/measure.py --ky target/release/ky --skip-lua "$@" \
    --iterations 20000000 --rounds 12 --output "$out/calculations.json"
python3 tools/benchmark/compare_zig.py "$@" --rounds 12 --build-rounds 6 --output "$out/native.json"
