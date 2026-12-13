# Pull request benchmark comparison

Base `5249bb27a926` and candidate `263e097cffcc` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

The compiler, SDK, runtime and templates are unchanged. The baseline release binary matches the candidate hash in [the previous comparison](../112/results.json). Both binaries used the same shortened README. Fixed-offset text slices repeat the document before timing.

All 165 measurements passed the regression gate. Two slower medians exceeded the review band with overlapping samples. In [30 alternating repeats per build](recheck.json), building and running primes changed from 224.516 ms to 224.575 ms (+0.03%). The native kernel changed from 16.346 ms to 16.142 ms (−1.25%). Both returned inside the review band. These measurements do not establish a compiler speedup.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 8.75 ms | 9.45 ms | +8.0% | within band |
| check RSS | closures | 6 | 7.91 MiB | 7.92 MiB | +0.1% | within band |
| build + run | closures | 6 | 259.01 ms | 252.43 ms | -2.5% | within band |
| build + run RSS | closures | 6 | 107.38 MiB | 107.34 MiB | -0.0% | within band |
| check | collections | 6 | 8.44 ms | 8.71 ms | +3.3% | within band |
| check RSS | collections | 6 | 7.89 MiB | 7.92 MiB | +0.4% | within band |
| build + run | collections | 6 | 376.68 ms | 375.24 ms | -0.4% | within band |
| build + run RSS | collections | 6 | 107.41 MiB | 107.39 MiB | -0.0% | within band |
| check | multimodule | 6 | 8.85 ms | 8.76 ms | -0.9% | within band |
| check RSS | multimodule | 6 | 8.12 MiB | 8.15 MiB | +0.3% | within band |
| build + run | multimodule | 6 | 218.53 ms | 218.49 ms | -0.0% | within band |
| build + run RSS | multimodule | 6 | 98.56 MiB | 98.54 MiB | -0.0% | within band |
| check | nested_loops | 6 | 8.74 ms | 8.78 ms | +0.5% | within band |
| check RSS | nested_loops | 6 | 7.89 MiB | 7.90 MiB | +0.1% | within band |
| build + run | nested_loops | 6 | 225.17 ms | 222.36 ms | -1.2% | within band |
| build + run RSS | nested_loops | 6 | 102.85 MiB | 102.87 MiB | +0.0% | within band |
| check | objects | 6 | 8.63 ms | 8.59 ms | -0.5% | within band |
| check RSS | objects | 6 | 7.89 MiB | 7.91 MiB | +0.2% | within band |
| build + run | objects | 6 | 261.16 ms | 267.24 ms | +2.3% | within band |
| build + run RSS | objects | 6 | 106.81 MiB | 106.81 MiB | +0.0% | within band |
| check | primes | 6 | 8.67 ms | 8.46 ms | -2.4% | within band |
| check RSS | primes | 6 | 7.90 MiB | 7.91 MiB | +0.1% | within band |
| build + run | primes | 6 | 241.45 ms | 278.36 ms | +15.3% | review |
| build + run RSS | primes | 6 | 104.16 MiB | 104.13 MiB | -0.0% | within band |
| check | startup | 6 | 9.74 ms | 9.87 ms | +1.3% | within band |
| check RSS | startup | 6 | 7.72 MiB | 7.72 MiB | +0.0% | within band |
| build + run | startup | 6 | 251.35 ms | 243.05 ms | -3.3% | within band |
| build + run RSS | startup | 6 | 95.89 MiB | 96.10 MiB | +0.2% | within band |
| check | switch_dispatch | 6 | 9.35 ms | 9.00 ms | -3.7% | within band |
| check RSS | switch_dispatch | 6 | 7.86 MiB | 7.88 MiB | +0.2% | within band |
| build + run | switch_dispatch | 6 | 239.30 ms | 236.54 ms | -1.2% | within band |
| build + run RSS | switch_dispatch | 6 | 101.58 MiB | 101.59 MiB | +0.0% | within band |
| check | type_contracts | 6 | 10.15 ms | 10.60 ms | +4.5% | within band |
| check RSS | type_contracts | 6 | 8.22 MiB | 8.20 MiB | -0.2% | within band |
| build + run | type_contracts | 6 | 229.44 ms | 229.80 ms | +0.2% | within band |
| build + run RSS | type_contracts | 6 | 102.20 MiB | 102.21 MiB | +0.0% | within band |
| check | type_heavy | 6 | 12.73 ms | 12.37 ms | -2.8% | within band |
| check RSS | type_heavy | 6 | 12.39 MiB | 12.52 MiB | +1.0% | within band |
| build + run | type_heavy | 6 | 524.88 ms | 514.58 ms | -2.0% | within band |
| build + run RSS | type_heavy | 6 | 156.47 MiB | 156.58 MiB | +0.1% | within band |
| check | typed_callbacks | 6 | 9.67 ms | 9.42 ms | -2.6% | within band |
| check RSS | typed_callbacks | 6 | 7.88 MiB | 7.90 MiB | +0.2% | within band |
| build + run | typed_callbacks | 6 | 365.65 ms | 360.08 ms | -1.5% | within band |
| build + run RSS | typed_callbacks | 6 | 106.09 MiB | 106.10 MiB | +0.0% | within band |
| check | unicode | 6 | 9.78 ms | 9.78 ms | -0.0% | within band |
| check RSS | unicode | 6 | 7.87 MiB | 7.88 MiB | +0.1% | within band |
| build + run | unicode | 6 | 223.97 ms | 226.80 ms | +1.3% | within band |
| build + run RSS | unicode | 6 | 104.08 MiB | 104.08 MiB | +0.0% | within band |
| phases | check/check | 8 | 1.84 ms | 1.91 ms | +3.7% | within band |
| phases | evaluate/session | 8 | 6.50 ms | 6.49 ms | -0.1% | within band |
| phases | gui/session | 8 | 6.22 ms | 6.23 ms | +0.1% | within band |
| phases | native/check | 8 | 81.17 µs | 81.23 µs | +0.1% | within band |
| phases | native/native_build | 8 | 100.06 ms | 99.12 ms | -0.9% | within band |
| phases | native/v2/first-launch | 8 | 107.84 ms | 107.94 ms | +0.1% | within band |
| phases | native/v2/repeat-launch | 8 | 5.20 ms | 5.31 ms | +2.1% | within band |
| phases | native/v2/kernel-16 | 8 | 14.21 ms | 15.82 ms | +11.4% | review |
| phases | science/session | 8 | 7.35 ms | 7.43 ms | +1.2% | within band |
| phases | services/session | 8 | 7.29 ms | 7.29 ms | +0.1% | within band |
| native | nested_loops | 6 | 2.24 ms | 2.16 ms | -3.2% | within band |
| native | primes | 6 | 3.71 ms | 3.56 ms | -4.0% | within band |
| native | switch_dispatch | 6 | 3.26 ms | 2.91 ms | -10.7% | review |
| native | type_heavy | 6 | 2.40 ms | 2.29 ms | -4.7% | within band |
| native | typed_callbacks | 6 | 2.80 ms | 2.75 ms | -1.6% | within band |
| native | prime_limit | 6 | 41.81 ms | 41.86 ms | +0.1% | within band |
| native | actors 1024 | 6 | 3.47 ms | 3.31 ms | -4.7% | within band |
| native | actors 8192 | 6 | 6.59 ms | 6.66 ms | +1.1% | within band |
| native | actors 32768 | 6 | 22.96 ms | 22.47 ms | -2.1% | within band |
| native | spectral 100 | 6 | 2.88 ms | 2.85 ms | -1.2% | within band |
| native | spectral 5500 | 6 | 1.37 s | 1.39 s | +1.2% | within band |
| native | nbody 1000 | 6 | 1.49 ms | 1.47 ms | -1.8% | within band |
| native | nbody 5000000 | 6 | 191.93 ms | 192.17 ms | +0.1% | within band |
| native | fannkuch 7 | 6 | 2.10 ms | 2.03 ms | -3.7% | within band |
| native | fannkuch 10 | 6 | 95.06 ms | 94.98 ms | -0.1% | within band |
| text | search | 16 | 7.05 µs | 6.97 µs | -1.1% | within band |
| text | preview | 16 | 40.49 ns | 39.73 ns | -1.9% | within band |
| text | preview16 | 16 | 39.75 ns | 39.28 ns | -1.2% | within band |
| text | preview64 | 16 | 39.18 ns | 38.86 ns | -0.8% | within band |
| text | suffix | 16 | 35.83 ns | 35.66 ns | -0.5% | within band |
| text | word | 16 | 218.79 ns | 216.19 ns | -1.2% | within band |
| text | word_back | 16 | 445.11 ns | 441.66 ns | -0.8% | within band |
| text | header | 16 | 31.96 ns | 32.71 ns | +2.3% | within band |
| text | trim | 16 | 8.42 ns | 8.60 ns | +2.2% | within band |
| text | greeting | 16 | 117.45 ns | 116.05 ns | -1.2% | within band |
| text | trim_spaces | 16 | 32.43 ns | 33.25 ns | +2.5% | within band |
| text | paragraph | 16 | 3.94 µs | 3.89 µs | -1.2% | within band |
| text | full_slice | 16 | 68.65 ns | 68.93 ns | +0.4% | within band |
| text | tiny | 16 | 49.31 ns | 47.15 ns | -4.4% | within band |
| text | mixed | 16 | 39.89 ns | 40.08 ns | +0.5% | within band |
| text | unicode_front | 16 | 42.80 ns | 43.15 ns | +0.8% | within band |
| text | unicode_end | 16 | 45.45 ns | 46.51 ns | +2.3% | within band |
| text | unicode_middle | 16 | 1.03 µs | 1.04 µs | +0.8% | within band |
| text | unicode_far | 16 | 800.69 ns | 798.26 ns | -0.3% | within band |
| collections | drain_1024 | 16 | 5.94 ns | 5.90 ns | -0.7% | within band |
| collections | drain_4096 | 16 | 5.74 ns | 5.64 ns | -1.9% | within band |
| collections | drain_8192 | 16 | 5.53 ns | 5.49 ns | -0.6% | within band |
| collections | rotate_4 | 16 | 8.71 ns | 8.64 ns | -0.8% | within band |
| collections | rotate_1024 | 16 | 8.86 ns | 8.87 ns | +0.0% | within band |
| collections | index | 16 | 5.93 ns | 6.00 ns | +1.2% | within band |
| collections | stack | 16 | 8.75 ns | 8.58 ns | -2.0% | within band |
| collections | slice | 16 | 3.14 µs | 3.11 µs | -0.8% | within band |
| collections | int_unique | 16 | 55.92 µs | 55.58 µs | -0.6% | within band |
| collections | int_four | 16 | 3.68 µs | 3.61 µs | -2.0% | within band |
| collections | split_lines | 16 | 2.44 µs | 2.41 µs | -1.1% | within band |
| collections | readme_lines | 16 | 1.36 µs | 1.33 µs | -2.0% | within band |
| collections | line_pipeline | 16 | 5.69 µs | 5.66 µs | -0.5% | within band |
| collections | ids_16_16 | 16 | 463.27 ns | 468.31 ns | +1.1% | within band |
| collections | ids_4096_1 | 16 | 9.91 µs | 9.92 µs | +0.1% | within band |
| collections | ids_4096_4 | 16 | 30.65 µs | 31.78 µs | +3.7% | within band |
| collections | ids_4096_8 | 16 | 40.38 µs | 40.51 µs | +0.3% | within band |
| collections | ids_4096_128 | 16 | 49.08 µs | 47.15 µs | -3.9% | within band |
| collections | ids_1024_1024 | 16 | 16.64 µs | 17.74 µs | +6.6% | within band |
| collections | ids_4096_4096 | 16 | 61.81 µs | 61.90 µs | +0.1% | within band |
| collections | ids_8192_8192 | 16 | 230.00 µs | 231.00 µs | +0.4% | within band |
| arrays | native_process | 13 | 21.02 ms | 21.09 ms | +0.3% | within band |
| arrays | wasm_call | 13 | 34.29 ms | 34.35 ms | +0.2% | within band |
| arrays | records | 13 | 8.35 ms | 8.44 ms | +1.1% | within band |
| arrays | repeated | 13 | 8.55 ms | 8.48 ms | -0.8% | within band |
| arrays | interfaces | 13 | 9.09 ms | 8.91 ms | -2.0% | within band |
| arrays | functions | 13 | 9.47 ms | 9.17 ms | -3.2% | within band |
| Wasm | wave grid | 10 | 83.70 µs | 84.47 µs | +0.9% | within band |
| proxy | 2 B x 1 p95 | 6 | 157.60 µs | 157.75 µs | +0.1% | within band |
| proxy | 2 B x 1 per request | 6 | 144.67 µs | 145.20 µs | +0.4% | within band |
| proxy | 2 B x 1 CPU | 6 | 52.54 µs | 52.48 µs | -0.1% | within band |
| proxy | 2 B x 3 p95 | 6 | 380.33 µs | 381.58 µs | +0.3% | within band |
| proxy | 2 B x 3 per request | 6 | 102.69 µs | 102.69 µs | +0.0% | within band |
| proxy | 2 B x 3 CPU | 6 | 51.69 µs | 51.60 µs | -0.2% | within band |
| proxy | 131072 B x 1 p95 | 6 | 214.79 µs | 213.56 µs | -0.6% | within band |
| proxy | 131072 B x 1 per request | 6 | 201.63 µs | 202.03 µs | +0.2% | within band |
| proxy | 131072 B x 1 CPU | 6 | 131.76 µs | 130.43 µs | -1.0% | within band |
| proxy | 131072 B x 3 p95 | 6 | 463.23 µs | 478.17 µs | +3.2% | within band |
| proxy | 131072 B x 3 per request | 6 | 144.27 µs | 145.40 µs | +0.8% | within band |
| proxy | 131072 B x 3 CPU | 6 | 143.91 µs | 144.18 µs | +0.2% | within band |
| HTTP | response | 6 | 1.41 µs | 1.42 µs | +0.7% | within band |
| HTTP | direct | 6 | 194.49 ns | 195.93 ns | +0.7% | within band |
| geometry | startup | 6 | 2.35 ms | 2.41 ms | +2.7% | within band |
| geometry | orientation | 6 | 14.95 ns | 14.92 ns | -0.2% | within band |
| desktop | geometry wall | 5 | 7.23 ms | 7.19 ms | -0.6% | within band |
| desktop | gui wall | 5 | 8.97 ms | 8.35 ms | -6.8% | within band |
| desktop | window_16 wall | 5 | 233.25 ms | 233.29 ms | +0.0% | within band |
| desktop | window_16 first_layout | 5 | 101.24 ms | 102.02 ms | +0.8% | within band |
| desktop | window_16 layout_pass | 5 | 328.54 µs | 329.46 µs | +0.3% | within band |
| desktop | window_256 wall | 5 | 233.30 ms | 249.80 ms | +7.1% | within band |
| desktop | window_256 first_layout | 5 | 98.38 ms | 103.13 ms | +4.8% | within band |
| desktop | window_256 layout_pass | 5 | 1.04 ms | 1.06 ms | +2.4% | within band |
| arithmetic | add | 6 | 12.79 ms | 12.39 ms | -3.1% | within band |
| arithmetic | subtract | 6 | 12.83 ms | 12.78 ms | -0.4% | within band |
| arithmetic | multiply | 6 | 16.73 ms | 17.30 ms | +3.4% | within band |
| arithmetic | remainder | 6 | 30.84 ms | 30.74 ms | -0.3% | within band |
| algorithms | Bubble | 12 | 657.65 µs | 631.90 µs | -3.9% | within band |
| algorithms | Insertion | 12 | 71.23 µs | 71.02 µs | -0.3% | within band |
| algorithms | Selection | 12 | 188.25 µs | 178.77 µs | -5.0% | within band |
| algorithms | Shell | 12 | 3.02 ms | 2.99 ms | -1.0% | within band |
| algorithms | Merge | 12 | 1.68 ms | 1.69 ms | +0.3% | within band |
| algorithms | Heap | 12 | 910.40 µs | 919.96 µs | +1.1% | within band |
| algorithms | Linear search | 12 | 393.17 µs | 394.04 µs | +0.2% | within band |
| algorithms | Binary search | 12 | 615.46 µs | 612.00 µs | -0.6% | within band |
| algorithms | Prefix scan | 12 | 71.12 µs | 70.00 µs | -1.6% | within band |
| algorithms | Branch | 12 | 45.77 µs | 45.62 µs | -0.3% | within band |
| algorithms | GCD | 12 | 2.92 ms | 2.92 ms | +0.1% | within band |
| algorithms | Float polynomial | 12 | 141.44 µs | 152.50 µs | +7.8% | within band |
| algorithms | Counting | 12 | 27.33 µs | 27.25 µs | -0.3% | within band |
| algorithms | Quicksort | 12 | 1.17 ms | 1.19 ms | +1.7% | within band |
| digits | training | 6 | 27.00 ms | 27.04 ms | +0.2% | within band |
| digits | fine tuning | 6 | 10.82 ms | 10.80 ms | -0.2% | within band |
| digits | inference | 6 | 11.88 ms | 11.93 ms | +0.4% | within band |
