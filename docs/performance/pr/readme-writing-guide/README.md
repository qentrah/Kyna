# Pull request benchmark comparison

Base `e7fe680889dc` and candidate `efa5f9bdaffe` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

This is a documentation-only control run. The two release builds use the same compiler, SDK, runtime and template sources. Both used the [same README input](https://github.com/qentrah/Kyna/blob/efa5f9bdaffef47bf0b5f1de06e725d2a4ed0c9e/README.md) for text and collection workloads. Timing differences do not establish a performance change.

The [comparison runner](https://github.com/qentrah/Kyna/tree/d1ecbe3a4153beb93da5c96fd53b0ce594750a8c/tools/benchmark/pr) ran outside the tracked tree. The text suite initially stopped because its temporary directory lacked the README. After restoring the input, the run resumed at that suite with the same executable hashes, revisions and completed samples. All 165 measurements passed the regression check. Three faster medians had overlapping sample ranges.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 8.71 ms | 8.60 ms | -1.3% | within band |
| check RSS | closures | 6 | 7.86 MiB | 7.91 MiB | +0.6% | within band |
| build + run | closures | 6 | 254.26 ms | 249.35 ms | -1.9% | within band |
| build + run RSS | closures | 6 | 107.38 MiB | 107.34 MiB | -0.0% | within band |
| check | collections | 6 | 8.03 ms | 7.99 ms | -0.5% | within band |
| check RSS | collections | 6 | 7.81 MiB | 7.81 MiB | +0.0% | within band |
| build + run | collections | 6 | 360.55 ms | 361.24 ms | +0.2% | within band |
| build + run RSS | collections | 6 | 107.37 MiB | 107.31 MiB | -0.1% | within band |
| check | multimodule | 6 | 8.69 ms | 8.57 ms | -1.3% | within band |
| check RSS | multimodule | 6 | 8.02 MiB | 8.06 MiB | +0.5% | within band |
| build + run | multimodule | 6 | 213.28 ms | 212.51 ms | -0.4% | within band |
| build + run RSS | multimodule | 6 | 98.66 MiB | 98.68 MiB | +0.0% | within band |
| check | nested_loops | 6 | 8.30 ms | 8.17 ms | -1.6% | within band |
| check RSS | nested_loops | 6 | 7.80 MiB | 7.81 MiB | +0.2% | within band |
| build + run | nested_loops | 6 | 221.52 ms | 218.82 ms | -1.2% | within band |
| build + run RSS | nested_loops | 6 | 102.86 MiB | 102.86 MiB | +0.0% | within band |
| check | objects | 6 | 8.51 ms | 8.62 ms | +1.3% | within band |
| check RSS | objects | 6 | 7.75 MiB | 7.77 MiB | +0.3% | within band |
| build + run | objects | 6 | 234.06 ms | 234.03 ms | -0.0% | within band |
| build + run RSS | objects | 6 | 106.80 MiB | 106.79 MiB | -0.0% | within band |
| check | primes | 6 | 9.31 ms | 9.05 ms | -2.9% | within band |
| check RSS | primes | 6 | 7.81 MiB | 7.84 MiB | +0.4% | within band |
| build + run | primes | 6 | 236.52 ms | 244.51 ms | +3.4% | within band |
| build + run RSS | primes | 6 | 104.05 MiB | 104.15 MiB | +0.1% | within band |
| check | startup | 6 | 8.88 ms | 8.78 ms | -1.1% | within band |
| check RSS | startup | 6 | 7.62 MiB | 7.64 MiB | +0.2% | within band |
| build + run | startup | 6 | 217.84 ms | 230.66 ms | +5.9% | within band |
| build + run RSS | startup | 6 | 95.71 MiB | 95.58 MiB | -0.1% | within band |
| check | switch_dispatch | 6 | 9.02 ms | 8.91 ms | -1.2% | within band |
| check RSS | switch_dispatch | 6 | 7.79 MiB | 7.80 MiB | +0.1% | within band |
| build + run | switch_dispatch | 6 | 227.56 ms | 221.01 ms | -2.9% | within band |
| build + run RSS | switch_dispatch | 6 | 101.48 MiB | 101.46 MiB | -0.0% | within band |
| check | type_contracts | 6 | 9.04 ms | 9.23 ms | +2.1% | within band |
| check RSS | type_contracts | 6 | 8.15 MiB | 8.15 MiB | +0.0% | within band |
| build + run | type_contracts | 6 | 227.90 ms | 223.21 ms | -2.1% | within band |
| build + run RSS | type_contracts | 6 | 102.23 MiB | 101.76 MiB | -0.5% | within band |
| check | type_heavy | 6 | 10.60 ms | 10.75 ms | +1.5% | within band |
| check RSS | type_heavy | 6 | 12.55 MiB | 12.44 MiB | -0.9% | within band |
| build + run | type_heavy | 6 | 510.00 ms | 508.98 ms | -0.2% | within band |
| build + run RSS | type_heavy | 6 | 156.80 MiB | 156.63 MiB | -0.1% | within band |
| check | typed_callbacks | 6 | 8.67 ms | 8.70 ms | +0.3% | within band |
| check RSS | typed_callbacks | 6 | 7.80 MiB | 7.83 MiB | +0.4% | within band |
| build + run | typed_callbacks | 6 | 337.77 ms | 337.37 ms | -0.1% | within band |
| build + run RSS | typed_callbacks | 6 | 106.05 MiB | 106.06 MiB | +0.0% | within band |
| check | unicode | 6 | 9.82 ms | 9.33 ms | -5.0% | within band |
| check RSS | unicode | 6 | 7.73 MiB | 7.74 MiB | +0.1% | within band |
| build + run | unicode | 6 | 220.32 ms | 223.73 ms | +1.5% | within band |
| build + run RSS | unicode | 6 | 104.12 MiB | 104.06 MiB | -0.1% | within band |
| phases | check/check | 8 | 1.89 ms | 1.92 ms | +1.8% | within band |
| phases | evaluate/session | 8 | 6.17 ms | 6.12 ms | -0.8% | within band |
| phases | gui/session | 8 | 6.04 ms | 6.05 ms | +0.2% | within band |
| phases | native/check | 8 | 86.31 µs | 82.60 µs | -4.3% | within band |
| phases | native/native_build | 8 | 97.32 ms | 96.74 ms | -0.6% | within band |
| phases | native/v2/first-launch | 8 | 116.74 ms | 118.59 ms | +1.6% | within band |
| phases | native/v2/repeat-launch | 8 | 5.55 ms | 5.48 ms | -1.3% | within band |
| phases | native/v2/kernel-16 | 8 | 16.96 ms | 16.77 ms | -1.2% | within band |
| phases | science/session | 8 | 6.01 ms | 6.01 ms | -0.0% | within band |
| phases | services/session | 8 | 5.98 ms | 6.01 ms | +0.6% | within band |
| native | nested_loops | 6 | 3.10 ms | 2.58 ms | -16.7% | review |
| native | primes | 6 | 3.56 ms | 3.18 ms | -10.6% | review |
| native | switch_dispatch | 6 | 2.49 ms | 2.32 ms | -7.0% | within band |
| native | type_heavy | 6 | 1.46 ms | 1.44 ms | -1.7% | within band |
| native | typed_callbacks | 6 | 2.41 ms | 2.26 ms | -6.0% | within band |
| native | prime_limit | 6 | 41.45 ms | 41.23 ms | -0.5% | within band |
| native | actors 1024 | 6 | 3.69 ms | 3.56 ms | -3.7% | within band |
| native | actors 8192 | 6 | 6.45 ms | 6.35 ms | -1.5% | within band |
| native | actors 32768 | 6 | 21.65 ms | 21.57 ms | -0.3% | within band |
| native | spectral 100 | 6 | 1.74 ms | 1.87 ms | +7.3% | within band |
| native | spectral 5500 | 6 | 1.34 s | 1.34 s | -0.1% | within band |
| native | nbody 1000 | 6 | 1.73 ms | 1.70 ms | -1.6% | within band |
| native | nbody 5000000 | 6 | 187.35 ms | 188.90 ms | +0.8% | within band |
| native | fannkuch 7 | 6 | 1.54 ms | 1.58 ms | +3.0% | within band |
| native | fannkuch 10 | 6 | 103.41 ms | 104.23 ms | +0.8% | within band |
| text | search | 16 | 12.52 µs | 12.91 µs | +3.1% | within band |
| text | preview | 16 | 38.93 ns | 38.63 ns | -0.8% | within band |
| text | preview16 | 16 | 37.76 ns | 37.89 ns | +0.3% | within band |
| text | preview64 | 16 | 38.14 ns | 38.28 ns | +0.4% | within band |
| text | suffix | 16 | 30.89 ns | 31.66 ns | +2.5% | within band |
| text | word | 16 | 201.86 ns | 205.51 ns | +1.8% | within band |
| text | word_back | 16 | 186.57 ns | 186.36 ns | -0.1% | within band |
| text | header | 16 | 29.72 ns | 30.43 ns | +2.4% | within band |
| text | trim | 16 | 8.38 ns | 8.32 ns | -0.8% | within band |
| text | greeting | 16 | 110.61 ns | 112.89 ns | +2.1% | within band |
| text | trim_spaces | 16 | 31.24 ns | 30.48 ns | -2.4% | within band |
| text | paragraph | 16 | 8.82 µs | 8.92 µs | +1.1% | within band |
| text | full_slice | 16 | 151.54 ns | 151.95 ns | +0.3% | within band |
| text | tiny | 16 | 44.70 ns | 44.06 ns | -1.4% | within band |
| text | mixed | 16 | 37.11 ns | 37.31 ns | +0.5% | within band |
| text | unicode_front | 16 | 39.42 ns | 40.63 ns | +3.1% | within band |
| text | unicode_end | 16 | 41.88 ns | 40.71 ns | -2.8% | within band |
| text | unicode_middle | 16 | 1.01 µs | 1.00 µs | -0.6% | within band |
| text | unicode_far | 16 | 774.31 ns | 768.21 ns | -0.8% | within band |
| collections | drain_1024 | 16 | 5.82 ns | 5.82 ns | +0.0% | within band |
| collections | drain_4096 | 16 | 5.68 ns | 5.68 ns | +0.0% | within band |
| collections | drain_8192 | 16 | 5.51 ns | 5.52 ns | +0.1% | within band |
| collections | rotate_4 | 16 | 8.59 ns | 8.60 ns | +0.1% | within band |
| collections | rotate_1024 | 16 | 8.76 ns | 8.68 ns | -0.9% | within band |
| collections | index | 16 | 5.63 ns | 5.65 ns | +0.5% | within band |
| collections | stack | 16 | 8.45 ns | 8.24 ns | -2.5% | within band |
| collections | slice | 16 | 2.95 µs | 2.94 µs | -0.2% | within band |
| collections | int_unique | 16 | 47.26 µs | 47.72 µs | +1.0% | within band |
| collections | int_four | 16 | 3.30 µs | 3.36 µs | +1.7% | within band |
| collections | split_lines | 16 | 3.63 µs | 3.65 µs | +0.6% | within band |
| collections | readme_lines | 16 | 2.12 µs | 2.17 µs | +2.2% | within band |
| collections | line_pipeline | 16 | 10.16 µs | 10.26 µs | +1.0% | within band |
| collections | ids_16_16 | 16 | 450.19 ns | 458.68 ns | +1.9% | within band |
| collections | ids_4096_1 | 16 | 9.52 µs | 9.52 µs | -0.0% | within band |
| collections | ids_4096_4 | 16 | 30.95 µs | 31.55 µs | +1.9% | within band |
| collections | ids_4096_8 | 16 | 42.62 µs | 41.33 µs | -3.0% | within band |
| collections | ids_4096_128 | 16 | 47.13 µs | 46.38 µs | -1.6% | within band |
| collections | ids_1024_1024 | 16 | 13.84 µs | 13.85 µs | +0.1% | within band |
| collections | ids_4096_4096 | 16 | 56.65 µs | 58.10 µs | +2.6% | within band |
| collections | ids_8192_8192 | 16 | 215.88 µs | 220.88 µs | +2.3% | within band |
| arrays | native_process | 13 | 20.53 ms | 20.68 ms | +0.8% | within band |
| arrays | wasm_call | 13 | 34.07 ms | 34.10 ms | +0.1% | within band |
| arrays | records | 13 | 7.75 ms | 7.80 ms | +0.6% | within band |
| arrays | repeated | 13 | 7.64 ms | 7.70 ms | +0.9% | within band |
| arrays | interfaces | 13 | 8.45 ms | 8.47 ms | +0.3% | within band |
| arrays | functions | 13 | 8.20 ms | 8.18 ms | -0.3% | within band |
| Wasm | wave grid | 10 | 80.52 µs | 80.98 µs | +0.6% | within band |
| proxy | 2 B x 1 p95 | 6 | 163.69 µs | 163.83 µs | +0.1% | within band |
| proxy | 2 B x 1 per request | 6 | 147.52 µs | 146.48 µs | -0.7% | within band |
| proxy | 2 B x 1 CPU | 6 | 55.25 µs | 55.44 µs | +0.3% | within band |
| proxy | 2 B x 3 p95 | 6 | 382.29 µs | 382.33 µs | +0.0% | within band |
| proxy | 2 B x 3 per request | 6 | 104.56 µs | 105.28 µs | +0.7% | within band |
| proxy | 2 B x 3 CPU | 6 | 54.71 µs | 54.78 µs | +0.1% | within band |
| proxy | 131072 B x 1 p95 | 6 | 248.46 µs | 268.65 µs | +8.1% | within band |
| proxy | 131072 B x 1 per request | 6 | 217.63 µs | 221.46 µs | +1.8% | within band |
| proxy | 131072 B x 1 CPU | 6 | 142.11 µs | 143.18 µs | +0.8% | within band |
| proxy | 131072 B x 3 p95 | 6 | 533.65 µs | 563.90 µs | +5.7% | within band |
| proxy | 131072 B x 3 per request | 6 | 156.39 µs | 157.81 µs | +0.9% | within band |
| proxy | 131072 B x 3 CPU | 6 | 157.04 µs | 158.15 µs | +0.7% | within band |
| HTTP | response | 6 | 1.55 µs | 1.55 µs | +0.1% | within band |
| HTTP | direct | 6 | 1.47 µs | 1.46 µs | -0.8% | within band |
| geometry | startup | 6 | 2.83 ms | 2.73 ms | -3.5% | within band |
| geometry | orientation | 6 | 15.11 ns | 15.22 ns | +0.7% | within band |
| desktop | geometry wall | 5 | 6.74 ms | 5.73 ms | -14.9% | review |
| desktop | gui wall | 5 | 8.64 ms | 9.32 ms | +7.9% | within band |
| desktop | window_16 wall | 5 | 249.39 ms | 249.73 ms | +0.1% | within band |
| desktop | window_16 first_layout | 5 | 95.12 ms | 102.23 ms | +7.5% | within band |
| desktop | window_16 layout_pass | 5 | 321.96 µs | 323.12 µs | +0.4% | within band |
| desktop | window_256 wall | 5 | 233.25 ms | 249.22 ms | +6.8% | within band |
| desktop | window_256 first_layout | 5 | 95.37 ms | 102.48 ms | +7.5% | within band |
| desktop | window_256 layout_pass | 5 | 1.04 ms | 1.04 ms | -0.1% | within band |
| arithmetic | add | 6 | 12.55 ms | 12.36 ms | -1.5% | within band |
| arithmetic | subtract | 6 | 13.02 ms | 13.03 ms | +0.2% | within band |
| arithmetic | multiply | 6 | 17.17 ms | 17.16 ms | -0.1% | within band |
| arithmetic | remainder | 6 | 30.77 ms | 30.91 ms | +0.4% | within band |
| algorithms | Bubble | 12 | 613.65 µs | 619.81 µs | +1.0% | within band |
| algorithms | Insertion | 12 | 80.40 µs | 80.38 µs | -0.0% | within band |
| algorithms | Selection | 12 | 194.69 µs | 191.25 µs | -1.8% | within band |
| algorithms | Shell | 12 | 3.05 ms | 3.02 ms | -1.0% | within band |
| algorithms | Merge | 12 | 1.70 ms | 1.68 ms | -0.7% | within band |
| algorithms | Heap | 12 | 919.48 µs | 921.96 µs | +0.3% | within band |
| algorithms | Linear search | 12 | 392.27 µs | 391.08 µs | -0.3% | within band |
| algorithms | Binary search | 12 | 620.10 µs | 615.69 µs | -0.7% | within band |
| algorithms | Prefix scan | 12 | 73.19 µs | 69.33 µs | -5.3% | within band |
| algorithms | Branch | 12 | 44.62 µs | 44.56 µs | -0.1% | within band |
| algorithms | GCD | 12 | 2.95 ms | 2.92 ms | -1.1% | within band |
| algorithms | Float polynomial | 12 | 150.08 µs | 141.44 µs | -5.8% | within band |
| algorithms | Counting | 12 | 27.15 µs | 27.12 µs | -0.1% | within band |
| algorithms | Quicksort | 12 | 1.17 ms | 1.17 ms | +0.6% | within band |
| digits | training | 6 | 26.96 ms | 26.97 ms | +0.0% | within band |
| digits | fine tuning | 6 | 10.80 ms | 10.83 ms | +0.2% | within band |
| digits | inference | 6 | 11.93 ms | 11.92 ms | -0.1% | within band |
