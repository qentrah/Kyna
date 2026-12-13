# Pull request benchmark comparison

Base `e7fe680889dc` and candidate `c605824a1de6` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 11.52 ms | 10.50 ms | -8.8% | within band |
| check RSS | closures | 6 | 7.89 MiB | 7.99 MiB | +1.3% | within band |
| build + run | closures | 6 | 263.89 ms | 271.79 ms | +3.0% | within band |
| build + run RSS | closures | 6 | 107.41 MiB | 107.39 MiB | -0.0% | within band |
| check | collections | 6 | 11.18 ms | 11.05 ms | -1.2% | within band |
| check RSS | collections | 6 | 7.84 MiB | 7.95 MiB | +1.5% | within band |
| build + run | collections | 6 | 368.37 ms | 364.21 ms | -1.1% | within band |
| build + run RSS | collections | 6 | 107.45 MiB | 107.41 MiB | -0.0% | within band |
| check | multimodule | 6 | 11.75 ms | 10.47 ms | -10.9% | review |
| check RSS | multimodule | 6 | 8.05 MiB | 8.22 MiB | +2.0% | within band |
| build + run | multimodule | 6 | 231.43 ms | 230.38 ms | -0.5% | within band |
| build + run RSS | multimodule | 6 | 98.43 MiB | 98.67 MiB | +0.2% | within band |
| check | nested_loops | 6 | 10.82 ms | 12.73 ms | +17.6% | review |
| check RSS | nested_loops | 6 | 7.83 MiB | 7.97 MiB | +1.8% | within band |
| build + run | nested_loops | 6 | 239.78 ms | 236.08 ms | -1.5% | within band |
| build + run RSS | nested_loops | 6 | 102.88 MiB | 102.87 MiB | -0.0% | within band |
| check | objects | 6 | 10.40 ms | 11.32 ms | +8.8% | within band |
| check RSS | objects | 6 | 7.77 MiB | 7.94 MiB | +2.1% | within band |
| build + run | objects | 6 | 266.92 ms | 254.29 ms | -4.7% | within band |
| build + run RSS | objects | 6 | 106.83 MiB | 106.80 MiB | -0.0% | within band |
| check | primes | 6 | 11.98 ms | 11.45 ms | -4.4% | within band |
| check RSS | primes | 6 | 7.83 MiB | 7.99 MiB | +2.1% | within band |
| build + run | primes | 6 | 243.06 ms | 249.57 ms | +2.7% | within band |
| build + run RSS | primes | 6 | 104.12 MiB | 104.13 MiB | +0.0% | within band |
| check | startup | 6 | 12.05 ms | 12.92 ms | +7.3% | within band |
| check RSS | startup | 6 | 7.64 MiB | 7.80 MiB | +2.0% | within band |
| build + run | startup | 6 | 222.12 ms | 227.46 ms | +2.4% | within band |
| build + run RSS | startup | 6 | 95.88 MiB | 95.94 MiB | +0.1% | within band |
| check | switch_dispatch | 6 | 11.74 ms | 10.93 ms | -6.9% | within band |
| check RSS | switch_dispatch | 6 | 7.79 MiB | 7.93 MiB | +1.8% | within band |
| build + run | switch_dispatch | 6 | 246.47 ms | 243.50 ms | -1.2% | within band |
| build + run RSS | switch_dispatch | 6 | 101.62 MiB | 101.33 MiB | -0.3% | within band |
| check | type_contracts | 6 | 10.96 ms | 10.66 ms | -2.7% | within band |
| check RSS | type_contracts | 6 | 8.16 MiB | 8.30 MiB | +1.6% | within band |
| build + run | type_contracts | 6 | 235.73 ms | 226.86 ms | -3.8% | within band |
| build + run RSS | type_contracts | 6 | 102.16 MiB | 102.25 MiB | +0.1% | within band |
| check | type_heavy | 6 | 12.87 ms | 12.99 ms | +0.9% | within band |
| check RSS | type_heavy | 6 | 12.41 MiB | 12.57 MiB | +1.3% | within band |
| build + run | type_heavy | 6 | 615.84 ms | 568.91 ms | -7.6% | within band |
| build + run RSS | type_heavy | 6 | 156.70 MiB | 156.72 MiB | +0.0% | within band |
| check | typed_callbacks | 6 | 13.63 ms | 13.66 ms | +0.2% | within band |
| check RSS | typed_callbacks | 6 | 7.83 MiB | 7.95 MiB | +1.6% | within band |
| build + run | typed_callbacks | 6 | 366.89 ms | 392.81 ms | +7.1% | within band |
| build + run RSS | typed_callbacks | 6 | 106.17 MiB | 105.44 MiB | -0.7% | within band |
| check | unicode | 6 | 14.46 ms | 15.47 ms | +6.9% | within band |
| check RSS | unicode | 6 | 7.73 MiB | 7.94 MiB | +2.6% | within band |
| build + run | unicode | 6 | 264.08 ms | 255.53 ms | -3.2% | within band |
| build + run RSS | unicode | 6 | 103.85 MiB | 104.11 MiB | +0.2% | within band |
| phases | check/check | 8 | 2.26 ms | 2.13 ms | -5.8% | within band |
| phases | evaluate/session | 8 | 8.80 ms | 9.86 ms | +12.0% | review |
| phases | gui/session | 8 | 9.86 ms | 10.51 ms | +6.5% | within band |
| phases | native/check | 8 | 82.02 µs | 85.48 µs | +4.2% | within band |
| phases | native/native_build | 8 | 138.96 ms | 136.73 ms | -1.6% | within band |
| phases | native/v2/first-launch | 8 | 100.53 ms | 99.49 ms | -1.0% | within band |
| phases | native/v2/repeat-launch | 8 | 4.37 ms | 4.37 ms | +0.1% | within band |
| phases | native/v2/kernel-16 | 8 | 16.28 ms | 16.17 ms | -0.7% | within band |
| phases | science/session | 8 | 9.45 ms | 9.94 ms | +5.2% | within band |
| phases | services/session | 8 | 9.95 ms | 11.27 ms | +13.2% | review |
| native | nested_loops | 6 | 2.73 ms | 2.57 ms | -5.9% | within band |
| native | primes | 6 | 3.36 ms | 3.49 ms | +3.6% | within band |
| native | switch_dispatch | 6 | 2.22 ms | 2.11 ms | -4.8% | within band |
| native | type_heavy | 6 | 2.57 ms | 2.59 ms | +0.9% | within band |
| native | typed_callbacks | 6 | 3.30 ms | 2.85 ms | -13.6% | review |
| native | prime_limit | 6 | 57.10 ms | 58.09 ms | +1.7% | within band |
| native | actors 1024 | 6 | 4.57 ms | 3.38 ms | -26.0% | review |
| native | actors 8192 | 6 | 7.78 ms | 8.35 ms | +7.4% | within band |
| native | actors 32768 | 6 | 25.76 ms | 26.60 ms | +3.3% | within band |
| native | spectral 100 | 6 | 2.90 ms | 3.13 ms | +7.9% | within band |
| native | spectral 5500 | 6 | 1.73 s | 1.74 s | +0.6% | within band |
| native | nbody 1000 | 6 | 1.66 ms | 1.89 ms | +13.6% | review |
| native | nbody 5000000 | 6 | 208.89 ms | 209.28 ms | +0.2% | within band |
| native | fannkuch 7 | 6 | 4.62 ms | 2.89 ms | -37.4% | review |
| native | fannkuch 10 | 6 | 107.54 ms | 107.76 ms | +0.2% | within band |
| text | search | 16 | 17.42 µs | 17.88 µs | +2.6% | within band |
| text | preview | 16 | 42.16 ns | 42.62 ns | +1.1% | within band |
| text | preview16 | 16 | 46.59 ns | 42.44 ns | -8.9% | within band |
| text | preview64 | 16 | 42.80 ns | 42.60 ns | -0.5% | within band |
| text | suffix | 16 | 34.32 ns | 33.86 ns | -1.3% | within band |
| text | word | 16 | 212.75 ns | 211.32 ns | -0.7% | within band |
| text | word_back | 16 | 380.61 ns | 394.22 ns | +3.6% | within band |
| text | header | 16 | 37.46 ns | 40.59 ns | +8.3% | within band |
| text | trim | 16 | 9.51 ns | 9.26 ns | -2.6% | within band |
| text | greeting | 16 | 165.48 ns | 135.90 ns | -17.9% | review |
| text | trim_spaces | 16 | 38.98 ns | 37.27 ns | -4.4% | within band |
| text | paragraph | 16 | 13.56 µs | 15.12 µs | +11.5% | review |
| text | full_slice | 16 | 224.48 ns | 224.32 ns | -0.1% | within band |
| text | tiny | 16 | 54.71 ns | 57.40 ns | +4.9% | within band |
| text | mixed | 16 | 44.57 ns | 40.25 ns | -9.7% | within band |
| text | unicode_front | 16 | 42.62 ns | 44.35 ns | +4.0% | within band |
| text | unicode_end | 16 | 43.21 ns | 44.56 ns | +3.1% | within band |
| text | unicode_middle | 16 | 1.22 µs | 1.13 µs | -7.2% | within band |
| text | unicode_far | 16 | 916.65 ns | 879.53 ns | -4.0% | within band |
| collections | drain_1024 | 16 | 6.49 ns | 6.53 ns | +0.6% | within band |
| collections | drain_4096 | 16 | 6.16 ns | 6.18 ns | +0.2% | within band |
| collections | drain_8192 | 16 | 6.09 ns | 6.29 ns | +3.3% | within band |
| collections | rotate_4 | 16 | 9.44 ns | 9.54 ns | +1.0% | within band |
| collections | rotate_1024 | 16 | 9.64 ns | 9.69 ns | +0.5% | within band |
| collections | index | 16 | 6.31 ns | 6.28 ns | -0.5% | within band |
| collections | stack | 16 | 9.11 ns | 9.13 ns | +0.2% | within band |
| collections | slice | 16 | 3.23 µs | 3.29 µs | +1.8% | within band |
| collections | int_unique | 16 | 51.01 µs | 51.69 µs | +1.3% | within band |
| collections | int_four | 16 | 3.66 µs | 3.71 µs | +1.6% | within band |
| collections | split_lines | 16 | 4.40 µs | 4.44 µs | +1.0% | within band |
| collections | readme_lines | 16 | 2.74 µs | 2.78 µs | +1.2% | within band |
| collections | line_pipeline | 16 | 13.34 µs | 13.16 µs | -1.3% | within band |
| collections | ids_16_16 | 16 | 482.66 ns | 476.48 ns | -1.3% | within band |
| collections | ids_4096_1 | 16 | 10.65 µs | 10.40 µs | -2.3% | within band |
| collections | ids_4096_4 | 16 | 34.26 µs | 36.82 µs | +7.5% | within band |
| collections | ids_4096_8 | 16 | 43.12 µs | 45.39 µs | +5.3% | within band |
| collections | ids_4096_128 | 16 | 50.44 µs | 51.93 µs | +2.9% | within band |
| collections | ids_1024_1024 | 16 | 15.61 µs | 15.94 µs | +2.1% | within band |
| collections | ids_4096_4096 | 16 | 62.23 µs | 62.33 µs | +0.2% | within band |
| collections | ids_8192_8192 | 16 | 246.27 µs | 245.69 µs | -0.2% | within band |
| arrays | native_process | 13 | 23.20 ms | 23.29 ms | +0.4% | within band |
| arrays | wasm_call | 13 | 37.35 ms | 37.48 ms | +0.3% | within band |
| arrays | records | 13 | 11.05 ms | 11.17 ms | +1.0% | within band |
| arrays | repeated | 13 | 11.15 ms | 11.03 ms | -1.0% | within band |
| arrays | interfaces | 13 | 10.40 ms | 11.27 ms | +8.4% | within band |
| arrays | functions | 13 | 10.58 ms | 10.67 ms | +0.9% | within band |
| Wasm | wave grid | 10 | 83.99 µs | 84.62 µs | +0.7% | within band |
| proxy | 2 B x 1 p95 | 6 | 210.50 µs | 215.08 µs | +2.2% | within band |
| proxy | 2 B x 1 per request | 6 | 163.80 µs | 161.69 µs | -1.3% | within band |
| proxy | 2 B x 1 CPU | 6 | 57.40 µs | 55.47 µs | -3.4% | within band |
| proxy | 2 B x 3 p95 | 6 | 512.69 µs | 516.33 µs | +0.7% | within band |
| proxy | 2 B x 3 per request | 6 | 110.78 µs | 108.68 µs | -1.9% | within band |
| proxy | 2 B x 3 CPU | 6 | 57.80 µs | 54.56 µs | -5.6% | within band |
| proxy | 131072 B x 1 p95 | 6 | 358.73 µs | 299.96 µs | -16.4% | review |
| proxy | 131072 B x 1 per request | 6 | 235.41 µs | 218.78 µs | -7.1% | within band |
| proxy | 131072 B x 1 CPU | 6 | 146.64 µs | 134.32 µs | -8.4% | within band |
| proxy | 131072 B x 3 p95 | 6 | 747.58 µs | 772.67 µs | +3.4% | within band |
| proxy | 131072 B x 3 per request | 6 | 157.52 µs | 150.54 µs | -4.4% | within band |
| proxy | 131072 B x 3 CPU | 6 | 159.92 µs | 148.87 µs | -6.9% | within band |
| HTTP | response | 6 | 1.60 µs | 1.41 µs | -11.4% | improved |
| HTTP | direct | 6 | 1.47 µs | 192.00 ns | -86.9% | improved |
| geometry | startup | 6 | 2.98 ms | 2.84 ms | -4.6% | within band |
| geometry | orientation | 6 | 15.14 ns | 15.26 ns | +0.8% | within band |
| desktop | geometry wall | 5 | 8.27 ms | 8.47 ms | +2.4% | within band |
| desktop | gui wall | 5 | 10.44 ms | 9.36 ms | -10.4% | review |
| desktop | window_16 wall | 5 | 249.85 ms | 249.91 ms | +0.0% | within band |
| desktop | window_16 first_layout | 5 | 104.18 ms | 104.92 ms | +0.7% | within band |
| desktop | window_16 layout_pass | 5 | 350.17 µs | 351.83 µs | +0.5% | within band |
| desktop | window_256 wall | 5 | 249.75 ms | 249.70 ms | -0.0% | within band |
| desktop | window_256 first_layout | 5 | 102.85 ms | 102.02 ms | -0.8% | within band |
| desktop | window_256 layout_pass | 5 | 1.11 ms | 1.12 ms | +1.4% | within band |
| arithmetic | add | 6 | 20.06 ms | 20.06 ms | +0.0% | within band |
| arithmetic | subtract | 6 | 14.86 ms | 14.84 ms | -0.1% | within band |
| arithmetic | multiply | 6 | 19.17 ms | 19.28 ms | +0.6% | within band |
| arithmetic | remainder | 6 | 35.90 ms | 35.24 ms | -1.8% | within band |
| algorithms | Bubble | 12 | 621.13 µs | 619.40 µs | -0.3% | within band |
| algorithms | Insertion | 12 | 78.48 µs | 78.33 µs | -0.2% | within band |
| algorithms | Selection | 12 | 189.71 µs | 190.54 µs | +0.4% | within band |
| algorithms | Shell | 12 | 3.18 ms | 3.19 ms | +0.4% | within band |
| algorithms | Merge | 12 | 1.78 ms | 1.78 ms | +0.0% | within band |
| algorithms | Heap | 12 | 949.46 µs | 949.60 µs | +0.0% | within band |
| algorithms | Linear search | 12 | 403.67 µs | 406.50 µs | +0.7% | within band |
| algorithms | Binary search | 12 | 674.90 µs | 672.38 µs | -0.4% | within band |
| algorithms | Prefix scan | 12 | 74.92 µs | 76.06 µs | +1.5% | within band |
| algorithms | Branch | 12 | 50.21 µs | 49.81 µs | -0.8% | within band |
| algorithms | GCD | 12 | 3.19 ms | 3.19 ms | -0.0% | within band |
| algorithms | Float polynomial | 12 | 159.83 µs | 152.85 µs | -4.4% | within band |
| algorithms | Counting | 12 | 29.77 µs | 29.79 µs | +0.1% | within band |
| algorithms | Quicksort | 12 | 1.22 ms | 1.21 ms | -0.3% | within band |
| digits | training | 6 | 28.08 ms | 28.21 ms | +0.5% | within band |
| digits | fine tuning | 6 | 11.19 ms | 11.17 ms | -0.2% | within band |
| digits | inference | 6 | 12.43 ms | 12.23 ms | -1.6% | within band |

## Follow-up measurements

The first pass flagged slower medians for nested-loop checking, evaluation, service startup, a short n-body run and paragraph conversion. Their sample ranges overlapped. All five landed within 2% of the base on a separate 30-sample run. The short fannkuch result changed direction, so that comparison is inconclusive. The first-pass samples above remain unchanged.

[Repeat samples](recheck.json) · [Suite method](../../../../tools/benchmark/pr/README.md)

| Workload | Base | PR | Change |
|---|---:|---:|---:|
| check / multimodule | 9.65 ms | 9.24 ms | -4.3% |
| check / nested_loops | 9.44 ms | 9.28 ms | -1.6% |
| phases / services/session | 7.36 ms | 7.49 ms | +1.7% |
| phases / evaluate/session | 7.43 ms | 7.39 ms | -0.6% |
| native / nbody 1000 | 1.57 ms | 1.57 ms | -0.4% |
| native / actors 1024 | 2.31 ms | 2.25 ms | -2.6% |
| native / typed_callbacks | 1.61 ms | 1.64 ms | +1.7% |
| native / fannkuch 7 | 2.42 ms | 2.81 ms | +16.0% |
| text / greeting | 117.23 ns | 117.93 ns | +0.6% |
| text / paragraph | 12.80 µs | 12.72 µs | -0.6% |

These Apple M4 runs measure the PR implementation at `c605824` against the merge of #107. The follow-up REPL filename normalization and editor dependency installation are outside these measurements. CI repeats the repository workloads on the submitted head. The local run includes separately maintained Kyna Labs algorithms and training. The raw report records hashes for the Labs inputs. New APIs without an equivalent on the base revision have separate [scene](../../../../tools/benchmark/scene/README.md), [HTTP worker](../../../../tools/benchmark/http_compare/workers-m4/README.md) and [upload](../../../../tools/benchmark/uploads/README.md) results.
