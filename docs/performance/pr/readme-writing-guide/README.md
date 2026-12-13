# Pull request benchmark comparison

Base `5249bb27a926` and candidate `c9d300c71ac8` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

The compiler, SDK, runtime and templates are unchanged. The baseline release binary matches the candidate hash in [the previous comparison](../112/results.json). Both binaries used the same revised README for text and collection workloads.

All 165 measurements passed the regression gate. Four slower medians exceeded the review band with overlapping samples. In [30 repeats per build](recheck.json), startup checking, repeat launch and the native kernel fell within the band. Desktop geometry swung from 23.1% slower to 19.5% faster in separate batches. Alternating the build order for 30 pairs gave medians of 4.446 ms and 4.488 ms (+0.9%). These timings do not establish a compiler speedup.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 10.12 ms | 10.97 ms | +8.4% | within band |
| check RSS | closures | 6 | 7.92 MiB | 7.94 MiB | +0.2% | within band |
| build + run | closures | 6 | 250.09 ms | 249.59 ms | -0.2% | within band |
| build + run RSS | closures | 6 | 107.38 MiB | 107.36 MiB | -0.0% | within band |
| check | collections | 6 | 8.53 ms | 8.46 ms | -0.9% | within band |
| check RSS | collections | 6 | 7.89 MiB | 7.91 MiB | +0.3% | within band |
| build + run | collections | 6 | 356.63 ms | 369.85 ms | +3.7% | within band |
| build + run RSS | collections | 6 | 107.41 MiB | 107.38 MiB | -0.0% | within band |
| check | multimodule | 6 | 8.86 ms | 8.66 ms | -2.3% | within band |
| check RSS | multimodule | 6 | 8.13 MiB | 8.14 MiB | +0.1% | within band |
| build + run | multimodule | 6 | 217.95 ms | 218.98 ms | +0.5% | within band |
| build + run RSS | multimodule | 6 | 98.62 MiB | 98.70 MiB | +0.1% | within band |
| check | nested_loops | 6 | 9.88 ms | 9.87 ms | -0.1% | within band |
| check RSS | nested_loops | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | nested_loops | 6 | 231.78 ms | 233.72 ms | +0.8% | within band |
| build + run RSS | nested_loops | 6 | 102.91 MiB | 102.98 MiB | +0.1% | within band |
| check | objects | 6 | 9.87 ms | 9.66 ms | -2.1% | within band |
| check RSS | objects | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | objects | 6 | 246.67 ms | 242.94 ms | -1.5% | within band |
| build + run RSS | objects | 6 | 106.84 MiB | 106.84 MiB | +0.0% | within band |
| check | primes | 6 | 9.87 ms | 10.38 ms | +5.2% | within band |
| check RSS | primes | 6 | 7.91 MiB | 7.91 MiB | +0.0% | within band |
| build + run | primes | 6 | 241.42 ms | 237.84 ms | -1.5% | within band |
| build + run RSS | primes | 6 | 104.13 MiB | 104.14 MiB | +0.0% | within band |
| check | startup | 6 | 10.61 ms | 12.60 ms | +18.8% | review |
| check RSS | startup | 6 | 7.72 MiB | 7.73 MiB | +0.2% | within band |
| build + run | startup | 6 | 226.35 ms | 218.25 ms | -3.6% | within band |
| build + run RSS | startup | 6 | 95.71 MiB | 95.71 MiB | +0.0% | within band |
| check | switch_dispatch | 6 | 10.96 ms | 10.49 ms | -4.2% | within band |
| check RSS | switch_dispatch | 6 | 7.84 MiB | 7.87 MiB | +0.3% | within band |
| build + run | switch_dispatch | 6 | 228.71 ms | 225.96 ms | -1.2% | within band |
| build + run RSS | switch_dispatch | 6 | 101.55 MiB | 101.53 MiB | -0.0% | within band |
| check | type_contracts | 6 | 10.36 ms | 10.54 ms | +1.7% | within band |
| check RSS | type_contracts | 6 | 8.22 MiB | 8.21 MiB | -0.1% | within band |
| build + run | type_contracts | 6 | 220.62 ms | 225.76 ms | +2.3% | within band |
| build + run RSS | type_contracts | 6 | 102.27 MiB | 102.27 MiB | +0.0% | within band |
| check | type_heavy | 6 | 11.80 ms | 11.76 ms | -0.4% | within band |
| check RSS | type_heavy | 6 | 12.40 MiB | 12.55 MiB | +1.2% | within band |
| build + run | type_heavy | 6 | 540.87 ms | 545.25 ms | +0.8% | within band |
| build + run RSS | type_heavy | 6 | 156.51 MiB | 156.23 MiB | -0.2% | within band |
| check | typed_callbacks | 6 | 9.94 ms | 10.11 ms | +1.7% | within band |
| check RSS | typed_callbacks | 6 | 7.88 MiB | 7.89 MiB | +0.1% | within band |
| build + run | typed_callbacks | 6 | 333.30 ms | 331.91 ms | -0.4% | within band |
| build + run RSS | typed_callbacks | 6 | 106.12 MiB | 106.05 MiB | -0.1% | within band |
| check | unicode | 6 | 9.64 ms | 9.22 ms | -4.4% | within band |
| check RSS | unicode | 6 | 7.86 MiB | 7.88 MiB | +0.2% | within band |
| build + run | unicode | 6 | 231.69 ms | 231.77 ms | +0.0% | within band |
| build + run RSS | unicode | 6 | 104.09 MiB | 104.09 MiB | +0.0% | within band |
| phases | check/check | 8 | 2.04 ms | 2.02 ms | -1.1% | within band |
| phases | evaluate/session | 8 | 7.28 ms | 7.38 ms | +1.3% | within band |
| phases | gui/session | 8 | 7.38 ms | 7.43 ms | +0.7% | within band |
| phases | native/check | 8 | 86.48 µs | 81.77 µs | -5.4% | within band |
| phases | native/native_build | 8 | 103.22 ms | 103.10 ms | -0.1% | within band |
| phases | native/v2/first-launch | 8 | 106.23 ms | 103.51 ms | -2.6% | within band |
| phases | native/v2/repeat-launch | 8 | 4.04 ms | 5.17 ms | +27.9% | review |
| phases | native/v2/kernel-16 | 8 | 12.63 ms | 15.63 ms | +23.8% | review |
| phases | science/session | 8 | 7.41 ms | 7.37 ms | -0.6% | within band |
| phases | services/session | 8 | 7.08 ms | 6.86 ms | -3.0% | within band |
| native | nested_loops | 6 | 2.86 ms | 2.50 ms | -12.6% | review |
| native | primes | 6 | 3.61 ms | 3.48 ms | -3.7% | within band |
| native | switch_dispatch | 6 | 2.84 ms | 2.62 ms | -7.9% | within band |
| native | type_heavy | 6 | 2.91 ms | 2.71 ms | -6.7% | within band |
| native | typed_callbacks | 6 | 3.05 ms | 3.29 ms | +7.9% | within band |
| native | prime_limit | 6 | 43.01 ms | 43.18 ms | +0.4% | within band |
| native | actors 1024 | 6 | 3.45 ms | 3.24 ms | -5.9% | within band |
| native | actors 8192 | 6 | 7.53 ms | 7.19 ms | -4.6% | within band |
| native | actors 32768 | 6 | 23.96 ms | 23.98 ms | +0.1% | within band |
| native | spectral 100 | 6 | 3.42 ms | 3.42 ms | -0.0% | within band |
| native | spectral 5500 | 6 | 1.38 s | 1.38 s | -0.1% | within band |
| native | nbody 1000 | 6 | 3.02 ms | 3.23 ms | +7.2% | within band |
| native | nbody 5000000 | 6 | 194.96 ms | 194.73 ms | -0.1% | within band |
| native | fannkuch 7 | 6 | 3.62 ms | 3.11 ms | -13.9% | review |
| native | fannkuch 10 | 6 | 97.65 ms | 97.64 ms | -0.0% | within band |
| text | search | 16 | 12.86 µs | 12.55 µs | -2.4% | within band |
| text | preview | 16 | 41.90 ns | 40.34 ns | -3.7% | within band |
| text | preview16 | 16 | 41.11 ns | 39.31 ns | -4.4% | within band |
| text | preview64 | 16 | 39.29 ns | 39.51 ns | +0.6% | within band |
| text | suffix | 16 | 33.99 ns | 33.88 ns | -0.3% | within band |
| text | word | 16 | 200.51 ns | 200.16 ns | -0.2% | within band |
| text | word_back | 16 | 215.38 ns | 216.03 ns | +0.3% | within band |
| text | header | 16 | 31.82 ns | 31.46 ns | -1.1% | within band |
| text | trim | 16 | 8.90 ns | 8.83 ns | -0.7% | within band |
| text | greeting | 16 | 116.44 ns | 118.08 ns | +1.4% | within band |
| text | trim_spaces | 16 | 31.89 ns | 31.73 ns | -0.5% | within band |
| text | paragraph | 16 | 9.64 µs | 9.59 µs | -0.5% | within band |
| text | full_slice | 16 | 163.72 ns | 161.91 ns | -1.1% | within band |
| text | tiny | 16 | 46.59 ns | 47.83 ns | +2.7% | within band |
| text | mixed | 16 | 39.83 ns | 40.00 ns | +0.4% | within band |
| text | unicode_front | 16 | 42.49 ns | 43.21 ns | +1.7% | within band |
| text | unicode_end | 16 | 43.99 ns | 45.25 ns | +2.9% | within band |
| text | unicode_middle | 16 | 1.06 µs | 1.06 µs | +0.4% | within band |
| text | unicode_far | 16 | 823.45 ns | 823.62 ns | +0.0% | within band |
| collections | drain_1024 | 16 | 5.92 ns | 5.88 ns | -0.7% | within band |
| collections | drain_4096 | 16 | 5.65 ns | 5.69 ns | +0.7% | within band |
| collections | drain_8192 | 16 | 5.53 ns | 5.67 ns | +2.7% | within band |
| collections | rotate_4 | 16 | 8.79 ns | 8.99 ns | +2.3% | within band |
| collections | rotate_1024 | 16 | 9.49 ns | 9.50 ns | +0.1% | within band |
| collections | index | 16 | 6.07 ns | 6.05 ns | -0.4% | within band |
| collections | stack | 16 | 8.90 ns | 8.82 ns | -0.8% | within band |
| collections | slice | 16 | 3.13 µs | 3.15 µs | +0.4% | within band |
| collections | int_unique | 16 | 55.12 µs | 57.52 µs | +4.3% | within band |
| collections | int_four | 16 | 3.55 µs | 3.62 µs | +2.1% | within band |
| collections | split_lines | 16 | 3.96 µs | 3.91 µs | -1.3% | within band |
| collections | readme_lines | 16 | 2.26 µs | 2.27 µs | +0.4% | within band |
| collections | line_pipeline | 16 | 10.76 µs | 10.66 µs | -1.0% | within band |
| collections | ids_16_16 | 16 | 467.99 ns | 469.69 ns | +0.4% | within band |
| collections | ids_4096_1 | 16 | 10.06 µs | 10.09 µs | +0.3% | within band |
| collections | ids_4096_4 | 16 | 31.24 µs | 31.59 µs | +1.1% | within band |
| collections | ids_4096_8 | 16 | 39.28 µs | 40.12 µs | +2.1% | within band |
| collections | ids_4096_128 | 16 | 47.31 µs | 47.04 µs | -0.6% | within band |
| collections | ids_1024_1024 | 16 | 15.56 µs | 16.66 µs | +7.0% | within band |
| collections | ids_4096_4096 | 16 | 61.79 µs | 61.67 µs | -0.2% | within band |
| collections | ids_8192_8192 | 16 | 231.10 µs | 230.02 µs | -0.5% | within band |
| arrays | native_process | 13 | 22.99 ms | 22.55 ms | -1.9% | within band |
| arrays | wasm_call | 13 | 36.99 ms | 38.76 ms | +4.8% | within band |
| arrays | records | 13 | 9.28 ms | 9.42 ms | +1.5% | within band |
| arrays | repeated | 13 | 8.36 ms | 8.46 ms | +1.2% | within band |
| arrays | interfaces | 13 | 10.12 ms | 10.13 ms | +0.1% | within band |
| arrays | functions | 13 | 10.65 ms | 10.55 ms | -1.0% | within band |
| Wasm | wave grid | 10 | 82.17 µs | 82.43 µs | +0.3% | within band |
| proxy | 2 B x 1 p95 | 6 | 157.42 µs | 146.92 µs | -6.7% | within band |
| proxy | 2 B x 1 per request | 6 | 142.57 µs | 136.48 µs | -4.3% | within band |
| proxy | 2 B x 1 CPU | 6 | 50.21 µs | 47.82 µs | -4.8% | within band |
| proxy | 2 B x 3 p95 | 6 | 371.44 µs | 371.29 µs | -0.0% | within band |
| proxy | 2 B x 3 per request | 6 | 100.23 µs | 100.16 µs | -0.1% | within band |
| proxy | 2 B x 3 CPU | 6 | 50.76 µs | 50.59 µs | -0.3% | within band |
| proxy | 131072 B x 1 p95 | 6 | 220.40 µs | 236.25 µs | +7.2% | within band |
| proxy | 131072 B x 1 per request | 6 | 194.61 µs | 196.58 µs | +1.0% | within band |
| proxy | 131072 B x 1 CPU | 6 | 125.55 µs | 125.33 µs | -0.2% | within band |
| proxy | 131072 B x 3 p95 | 6 | 488.33 µs | 536.04 µs | +9.8% | within band |
| proxy | 131072 B x 3 per request | 6 | 137.55 µs | 142.83 µs | +3.8% | within band |
| proxy | 131072 B x 3 CPU | 6 | 137.07 µs | 139.79 µs | +2.0% | within band |
| HTTP | response | 6 | 1.39 µs | 1.39 µs | +0.1% | within band |
| HTTP | direct | 6 | 201.41 ns | 202.76 ns | +0.7% | within band |
| geometry | startup | 6 | 2.67 ms | 2.50 ms | -6.3% | within band |
| geometry | orientation | 6 | 14.86 ns | 14.86 ns | -0.0% | within band |
| desktop | geometry wall | 5 | 6.73 ms | 8.29 ms | +23.1% | review |
| desktop | gui wall | 5 | 10.22 ms | 11.17 ms | +9.3% | within band |
| desktop | window_16 wall | 5 | 250.97 ms | 249.63 ms | -0.5% | within band |
| desktop | window_16 first_layout | 5 | 107.47 ms | 105.39 ms | -1.9% | within band |
| desktop | window_16 layout_pass | 5 | 370.62 µs | 368.08 µs | -0.7% | within band |
| desktop | window_256 wall | 5 | 249.85 ms | 249.58 ms | -0.1% | within band |
| desktop | window_256 first_layout | 5 | 106.56 ms | 105.45 ms | -1.0% | within band |
| desktop | window_256 layout_pass | 5 | 1.10 ms | 1.11 ms | +1.5% | within band |
| arithmetic | add | 6 | 13.90 ms | 13.91 ms | +0.1% | within band |
| arithmetic | subtract | 6 | 13.21 ms | 13.02 ms | -1.4% | within band |
| arithmetic | multiply | 6 | 18.17 ms | 18.33 ms | +0.9% | within band |
| arithmetic | remainder | 6 | 31.58 ms | 31.41 ms | -0.6% | within band |
| algorithms | Bubble | 12 | 662.04 µs | 663.04 µs | +0.2% | within band |
| algorithms | Insertion | 12 | 75.27 µs | 78.94 µs | +4.9% | within band |
| algorithms | Selection | 12 | 189.08 µs | 195.12 µs | +3.2% | within band |
| algorithms | Shell | 12 | 3.16 ms | 3.14 ms | -0.6% | within band |
| algorithms | Merge | 12 | 1.75 ms | 1.76 ms | +0.5% | within band |
| algorithms | Heap | 12 | 965.19 µs | 957.48 µs | -0.8% | within band |
| algorithms | Linear search | 12 | 429.48 µs | 418.50 µs | -2.6% | within band |
| algorithms | Binary search | 12 | 694.48 µs | 691.00 µs | -0.5% | within band |
| algorithms | Prefix scan | 12 | 74.98 µs | 74.79 µs | -0.3% | within band |
| algorithms | Branch | 12 | 49.19 µs | 49.40 µs | +0.4% | within band |
| algorithms | GCD | 12 | 3.04 ms | 3.03 ms | -0.5% | within band |
| algorithms | Float polynomial | 12 | 152.31 µs | 152.77 µs | +0.3% | within band |
| algorithms | Counting | 12 | 28.25 µs | 30.42 µs | +7.7% | within band |
| algorithms | Quicksort | 12 | 1.24 ms | 1.23 ms | -0.9% | within band |
| digits | training | 6 | 28.10 ms | 27.42 ms | -2.4% | within band |
| digits | fine tuning | 6 | 11.12 ms | 11.20 ms | +0.7% | within band |
| digits | inference | 6 | 12.20 ms | 12.05 ms | -1.3% | within band |
