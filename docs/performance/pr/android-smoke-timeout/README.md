# Pull request benchmark comparison

Base `a7189dacc1d8` and candidate `d941f409bb0d` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

Only the Android test verifier, its tests and CI discovery changed. Both release binaries match the hashes in [the previous comparison](../readme-writing-guide/results.json). The compiler sources are identical. This comparison measures host performance and cannot diagnose an Android emulator stall.

All 165 measurements passed the regression gate. Four median differences exceeded the review band with overlapping sample ranges. The [30-sample repeats](recheck.json) returned all four to the band. Desktop geometry went from +21.7% in separate batches to +0.07% in alternating pairs (4.329 ms and 4.332 ms). Spectral norm, n-body and fannkuch measured −2.02%, −1.03% and −0.13% respectively.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 8.21 ms | 8.15 ms | -0.7% | within band |
| check RSS | closures | 6 | 7.92 MiB | 7.94 MiB | +0.2% | within band |
| build + run | closures | 6 | 250.98 ms | 249.38 ms | -0.6% | within band |
| build + run RSS | closures | 6 | 107.37 MiB | 107.38 MiB | +0.0% | within band |
| check | collections | 6 | 8.71 ms | 8.53 ms | -2.2% | within band |
| check RSS | collections | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | collections | 6 | 376.11 ms | 375.68 ms | -0.1% | within band |
| build + run RSS | collections | 6 | 107.30 MiB | 107.29 MiB | -0.0% | within band |
| check | multimodule | 6 | 8.42 ms | 8.36 ms | -0.7% | within band |
| check RSS | multimodule | 6 | 8.12 MiB | 8.14 MiB | +0.2% | within band |
| build + run | multimodule | 6 | 218.23 ms | 218.13 ms | -0.0% | within band |
| build + run RSS | multimodule | 6 | 98.48 MiB | 98.69 MiB | +0.2% | within band |
| check | nested_loops | 6 | 8.23 ms | 8.34 ms | +1.3% | within band |
| check RSS | nested_loops | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | nested_loops | 6 | 220.72 ms | 219.94 ms | -0.4% | within band |
| build + run RSS | nested_loops | 6 | 103.04 MiB | 102.92 MiB | -0.1% | within band |
| check | objects | 6 | 8.25 ms | 8.21 ms | -0.6% | within band |
| check RSS | objects | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | objects | 6 | 237.19 ms | 238.97 ms | +0.8% | within band |
| build + run RSS | objects | 6 | 106.80 MiB | 106.81 MiB | +0.0% | within band |
| check | primes | 6 | 8.29 ms | 8.25 ms | -0.5% | within band |
| check RSS | primes | 6 | 7.91 MiB | 7.91 MiB | +0.0% | within band |
| build + run | primes | 6 | 230.57 ms | 229.28 ms | -0.6% | within band |
| build + run RSS | primes | 6 | 104.16 MiB | 104.14 MiB | -0.0% | within band |
| check | startup | 6 | 8.16 ms | 8.36 ms | +2.4% | within band |
| check RSS | startup | 6 | 7.72 MiB | 7.72 MiB | +0.0% | within band |
| build + run | startup | 6 | 214.23 ms | 216.87 ms | +1.2% | within band |
| build + run RSS | startup | 6 | 95.82 MiB | 95.65 MiB | -0.2% | within band |
| check | switch_dispatch | 6 | 8.23 ms | 8.22 ms | -0.2% | within band |
| check RSS | switch_dispatch | 6 | 7.86 MiB | 7.88 MiB | +0.2% | within band |
| build + run | switch_dispatch | 6 | 224.27 ms | 221.76 ms | -1.1% | within band |
| build + run RSS | switch_dispatch | 6 | 101.49 MiB | 101.52 MiB | +0.0% | within band |
| check | type_contracts | 6 | 8.63 ms | 8.75 ms | +1.5% | within band |
| check RSS | type_contracts | 6 | 8.21 MiB | 8.21 MiB | +0.0% | within band |
| build + run | type_contracts | 6 | 216.55 ms | 219.67 ms | +1.4% | within band |
| build + run RSS | type_contracts | 6 | 102.26 MiB | 102.25 MiB | -0.0% | within band |
| check | type_heavy | 6 | 10.84 ms | 10.92 ms | +0.7% | within band |
| check RSS | type_heavy | 6 | 12.38 MiB | 12.49 MiB | +0.9% | within band |
| build + run | type_heavy | 6 | 491.56 ms | 491.15 ms | -0.1% | within band |
| build + run RSS | type_heavy | 6 | 156.51 MiB | 156.47 MiB | -0.0% | within band |
| check | typed_callbacks | 6 | 8.23 ms | 8.18 ms | -0.6% | within band |
| check RSS | typed_callbacks | 6 | 7.88 MiB | 7.89 MiB | +0.1% | within band |
| build + run | typed_callbacks | 6 | 373.03 ms | 350.52 ms | -6.0% | within band |
| build + run RSS | typed_callbacks | 6 | 106.02 MiB | 106.03 MiB | +0.0% | within band |
| check | unicode | 6 | 8.16 ms | 8.14 ms | -0.4% | within band |
| check RSS | unicode | 6 | 7.87 MiB | 7.88 MiB | +0.1% | within band |
| build + run | unicode | 6 | 226.96 ms | 226.59 ms | -0.2% | within band |
| build + run RSS | unicode | 6 | 104.10 MiB | 104.08 MiB | -0.0% | within band |
| phases | check/check | 8 | 1.93 ms | 1.97 ms | +1.8% | within band |
| phases | evaluate/session | 8 | 6.32 ms | 6.23 ms | -1.5% | within band |
| phases | gui/session | 8 | 6.00 ms | 6.11 ms | +1.9% | within band |
| phases | native/check | 8 | 83.02 µs | 81.29 µs | -2.1% | within band |
| phases | native/native_build | 8 | 96.52 ms | 96.81 ms | +0.3% | within band |
| phases | native/v2/first-launch | 8 | 110.77 ms | 111.46 ms | +0.6% | within band |
| phases | native/v2/repeat-launch | 8 | 5.35 ms | 5.50 ms | +2.8% | within band |
| phases | native/v2/kernel-16 | 8 | 17.11 ms | 17.19 ms | +0.5% | within band |
| phases | science/session | 8 | 6.14 ms | 6.19 ms | +0.8% | within band |
| phases | services/session | 8 | 6.10 ms | 5.98 ms | -1.9% | within band |
| native | nested_loops | 6 | 2.96 ms | 2.73 ms | -7.6% | within band |
| native | primes | 6 | 3.52 ms | 3.36 ms | -4.8% | within band |
| native | switch_dispatch | 6 | 2.87 ms | 2.70 ms | -5.8% | within band |
| native | type_heavy | 6 | 2.87 ms | 2.63 ms | -8.2% | within band |
| native | typed_callbacks | 6 | 2.67 ms | 2.52 ms | -5.4% | within band |
| native | prime_limit | 6 | 40.54 ms | 40.47 ms | -0.2% | within band |
| native | actors 1024 | 6 | 3.79 ms | 3.56 ms | -6.1% | within band |
| native | actors 8192 | 6 | 6.37 ms | 6.28 ms | -1.4% | within band |
| native | actors 32768 | 6 | 21.05 ms | 21.10 ms | +0.2% | within band |
| native | spectral 100 | 6 | 3.47 ms | 3.11 ms | -10.3% | review |
| native | spectral 5500 | 6 | 1.35 s | 1.35 s | -0.0% | within band |
| native | nbody 1000 | 6 | 3.22 ms | 2.82 ms | -12.3% | review |
| native | nbody 5000000 | 6 | 186.48 ms | 186.81 ms | +0.2% | within band |
| native | fannkuch 7 | 6 | 3.29 ms | 2.88 ms | -12.4% | review |
| native | fannkuch 10 | 6 | 92.22 ms | 92.37 ms | +0.2% | within band |
| text | search | 16 | 6.90 µs | 7.01 µs | +1.6% | within band |
| text | preview | 16 | 38.54 ns | 39.08 ns | +1.4% | within band |
| text | preview16 | 16 | 37.49 ns | 38.69 ns | +3.2% | within band |
| text | preview64 | 16 | 39.01 ns | 39.66 ns | +1.7% | within band |
| text | suffix | 16 | 32.66 ns | 33.59 ns | +2.8% | within band |
| text | word | 16 | 207.07 ns | 208.42 ns | +0.6% | within band |
| text | word_back | 16 | 431.47 ns | 432.97 ns | +0.3% | within band |
| text | header | 16 | 30.95 ns | 31.43 ns | +1.6% | within band |
| text | trim | 16 | 8.34 ns | 8.28 ns | -0.7% | within band |
| text | greeting | 16 | 114.18 ns | 115.32 ns | +1.0% | within band |
| text | trim_spaces | 16 | 32.47 ns | 31.35 ns | -3.4% | within band |
| text | paragraph | 16 | 3.83 µs | 3.71 µs | -3.1% | within band |
| text | full_slice | 16 | 67.26 ns | 66.07 ns | -1.8% | within band |
| text | tiny | 16 | 50.02 ns | 49.90 ns | -0.2% | within band |
| text | mixed | 16 | 40.02 ns | 40.40 ns | +0.9% | within band |
| text | unicode_front | 16 | 43.65 ns | 44.76 ns | +2.5% | within band |
| text | unicode_end | 16 | 44.95 ns | 45.56 ns | +1.4% | within band |
| text | unicode_middle | 16 | 1.03 µs | 1.02 µs | -1.1% | within band |
| text | unicode_far | 16 | 785.46 ns | 778.56 ns | -0.9% | within band |
| collections | drain_1024 | 16 | 5.78 ns | 5.78 ns | +0.0% | within band |
| collections | drain_4096 | 16 | 5.66 ns | 5.67 ns | +0.1% | within band |
| collections | drain_8192 | 16 | 5.48 ns | 5.50 ns | +0.4% | within band |
| collections | rotate_4 | 16 | 8.59 ns | 8.56 ns | -0.3% | within band |
| collections | rotate_1024 | 16 | 8.77 ns | 8.77 ns | +0.0% | within band |
| collections | index | 16 | 5.62 ns | 5.65 ns | +0.5% | within band |
| collections | stack | 16 | 8.28 ns | 8.38 ns | +1.2% | within band |
| collections | slice | 16 | 2.95 µs | 2.96 µs | +0.4% | within band |
| collections | int_unique | 16 | 51.39 µs | 50.47 µs | -1.8% | within band |
| collections | int_four | 16 | 3.38 µs | 3.40 µs | +0.6% | within band |
| collections | split_lines | 16 | 2.33 µs | 2.42 µs | +3.8% | within band |
| collections | readme_lines | 16 | 1.27 µs | 1.27 µs | -0.5% | within band |
| collections | line_pipeline | 16 | 5.49 µs | 5.44 µs | -0.9% | within band |
| collections | ids_16_16 | 16 | 453.67 ns | 451.07 ns | -0.6% | within band |
| collections | ids_4096_1 | 16 | 9.51 µs | 9.58 µs | +0.7% | within band |
| collections | ids_4096_4 | 16 | 30.25 µs | 30.03 µs | -0.7% | within band |
| collections | ids_4096_8 | 16 | 38.81 µs | 40.48 µs | +4.3% | within band |
| collections | ids_4096_128 | 16 | 45.77 µs | 46.53 µs | +1.7% | within band |
| collections | ids_1024_1024 | 16 | 15.88 µs | 15.09 µs | -4.9% | within band |
| collections | ids_4096_4096 | 16 | 59.62 µs | 61.69 µs | +3.5% | within band |
| collections | ids_8192_8192 | 16 | 221.73 µs | 223.17 µs | +0.6% | within band |
| arrays | native_process | 13 | 20.77 ms | 20.62 ms | -0.7% | within band |
| arrays | wasm_call | 13 | 34.13 ms | 34.02 ms | -0.3% | within band |
| arrays | records | 13 | 7.91 ms | 7.80 ms | -1.4% | within band |
| arrays | repeated | 13 | 7.76 ms | 7.74 ms | -0.2% | within band |
| arrays | interfaces | 13 | 8.64 ms | 8.58 ms | -0.8% | within band |
| arrays | functions | 13 | 8.33 ms | 8.35 ms | +0.2% | within band |
| Wasm | wave grid | 10 | 80.78 µs | 80.70 µs | -0.1% | within band |
| proxy | 2 B x 1 p95 | 6 | 152.42 µs | 151.29 µs | -0.7% | within band |
| proxy | 2 B x 1 per request | 6 | 142.39 µs | 142.96 µs | +0.4% | within band |
| proxy | 2 B x 1 CPU | 6 | 51.95 µs | 51.92 µs | -0.1% | within band |
| proxy | 2 B x 3 p95 | 6 | 369.10 µs | 375.06 µs | +1.6% | within band |
| proxy | 2 B x 3 per request | 6 | 101.45 µs | 101.58 µs | +0.1% | within band |
| proxy | 2 B x 3 CPU | 6 | 51.20 µs | 51.51 µs | +0.6% | within band |
| proxy | 131072 B x 1 p95 | 6 | 212.63 µs | 208.27 µs | -2.0% | within band |
| proxy | 131072 B x 1 per request | 6 | 200.49 µs | 199.33 µs | -0.6% | within band |
| proxy | 131072 B x 1 CPU | 6 | 129.82 µs | 129.62 µs | -0.2% | within band |
| proxy | 131072 B x 3 p95 | 6 | 453.60 µs | 454.29 µs | +0.2% | within band |
| proxy | 131072 B x 3 per request | 6 | 143.28 µs | 143.61 µs | +0.2% | within band |
| proxy | 131072 B x 3 CPU | 6 | 142.57 µs | 142.71 µs | +0.1% | within band |
| HTTP | response | 6 | 1.41 µs | 1.41 µs | +0.1% | within band |
| HTTP | direct | 6 | 198.15 ns | 195.86 ns | -1.2% | within band |
| geometry | startup | 6 | 2.15 ms | 2.21 ms | +2.7% | within band |
| geometry | orientation | 6 | 14.84 ns | 14.84 ns | +0.0% | within band |
| desktop | geometry wall | 5 | 7.17 ms | 8.72 ms | +21.7% | review |
| desktop | gui wall | 5 | 8.07 ms | 8.41 ms | +4.2% | within band |
| desktop | window_16 wall | 5 | 233.20 ms | 233.36 ms | +0.1% | within band |
| desktop | window_16 first_layout | 5 | 94.40 ms | 94.11 ms | -0.3% | within band |
| desktop | window_16 layout_pass | 5 | 346.12 µs | 330.00 µs | -4.7% | within band |
| desktop | window_256 wall | 5 | 233.33 ms | 233.57 ms | +0.1% | within band |
| desktop | window_256 first_layout | 5 | 94.75 ms | 95.21 ms | +0.5% | within band |
| desktop | window_256 layout_pass | 5 | 1.04 ms | 1.04 ms | +0.1% | within band |
| arithmetic | add | 6 | 12.39 ms | 12.42 ms | +0.2% | within band |
| arithmetic | subtract | 6 | 12.63 ms | 12.35 ms | -2.2% | within band |
| arithmetic | multiply | 6 | 16.57 ms | 16.64 ms | +0.4% | within band |
| arithmetic | remainder | 6 | 30.79 ms | 30.87 ms | +0.3% | within band |
| algorithms | Bubble | 12 | 643.25 µs | 631.73 µs | -1.8% | within band |
| algorithms | Insertion | 12 | 71.35 µs | 70.67 µs | -1.0% | within band |
| algorithms | Selection | 12 | 180.25 µs | 179.98 µs | -0.2% | within band |
| algorithms | Shell | 12 | 3.00 ms | 2.98 ms | -0.7% | within band |
| algorithms | Merge | 12 | 1.67 ms | 1.70 ms | +1.7% | within band |
| algorithms | Heap | 12 | 909.52 µs | 908.60 µs | -0.1% | within band |
| algorithms | Linear search | 12 | 396.42 µs | 388.58 µs | -2.0% | within band |
| algorithms | Binary search | 12 | 616.71 µs | 610.81 µs | -1.0% | within band |
| algorithms | Prefix scan | 12 | 70.58 µs | 70.10 µs | -0.7% | within band |
| algorithms | Branch | 12 | 45.38 µs | 45.10 µs | -0.6% | within band |
| algorithms | GCD | 12 | 2.92 ms | 2.92 ms | +0.1% | within band |
| algorithms | Float polynomial | 12 | 152.40 µs | 142.10 µs | -6.8% | within band |
| algorithms | Counting | 12 | 27.19 µs | 27.06 µs | -0.5% | within band |
| algorithms | Quicksort | 12 | 1.18 ms | 1.17 ms | -0.9% | within band |
| digits | training | 6 | 27.11 ms | 26.98 ms | -0.5% | within band |
| digits | fine tuning | 6 | 10.83 ms | 10.81 ms | -0.2% | within band |
| digits | inference | 6 | 11.89 ms | 11.88 ms | -0.1% | within band |
