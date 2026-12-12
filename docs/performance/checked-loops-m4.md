# Checked loops and native compilation on Apple M4

Measured on Apple M4 with Kyna 1.0.18 plus the checked loop changes and rustc 1.98.1. Timing differences depend on host, workload and toolchain. The cross-language harness lives separately in Kyna Labs.

## Conditional arithmetic

A single-threaded Kyna loop visited 262,144 integers. For every value below 2048 it added three times the value to the accumulator. Otherwise it subtracted the value. Inputs used the recurrence `x = x * 48271 % 2147483647` and `value = x % 4096`, rotating seeds 910 through 913. The timer covered only the reduction. The harness checked each answer independently.

Over sixteen alternating measurements after warmup, the median fell from 0.7292 ms to 0.2339 ms (3.12×). Both builds used the same compiler source except for enabling the conditional selection path. The emitter accepts only simple operations on uncaptured integers that assign to the same local in both branches. It evaluates the condition once and checks the selected overflow flag. Tracing or overflow uses the original selected arithmetic, preserving the operator span and failure order.

## Loops and compilation

Each loop accumulated `i % 97` for two million iterations from zero with the limit supplied at runtime. Twelve rotated trials gave medians of 0.8604 ms for `for`, 0.8564 ms for counted `loop` and 0.8520 ms for `while`. Treat these as effectively tied.

The same standalone `for` program was built with a fresh private cache and with `KYNA_PRECOMPILE_RUNTIME=0`. The first automatic build took 684.2 ms including runtime compilation, compared with 281.9 ms when disabled. Over eight subsequent alternating trials per mode, creating a fresh executable took a median of 107.0 ms with runtime reuse and 281.2 ms without it. Every executable produced the expected result. Cargo-backed GUI, science and service builds follow a different path.

## Integer arrays

For 8,192 integers from the same recurrence with seed 910 and an offset of −2048, the builtin sort took 0.0823 ms and removal of duplicates took 0.1535 ms. The saved 1.0.16 build took 0.3730 ms and 6.2272 ms respectively. These twelve-trial medians include changes between releases. Each run verified every element, input preservation and first occurrence order for unique values.

Kyna implements the measured application logic. Rust supplies checked native operations, sorting of compact integer buffers and hash-based membership for duplicate removal. Mixed values and custom comparators retain their existing semantics. For discussion of the builtin API, see [sort aliases #46](https://github.com/qentrah/Kyna/issues/46) and [algorithm library scope #47](https://github.com/qentrah/Kyna/issues/47).
