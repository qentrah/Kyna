# Pull request benchmark comparison

Base `e7fe680889dc` and candidate `6a3130584bab` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 14.49 ms | 15.99 ms | +10.3% | review |
| check RSS | closures | 6 | 7.88 MiB | 7.96 MiB | +1.1% | within band |
| build + run | closures | 6 | 355.27 ms | 341.50 ms | -3.9% | within band |
| build + run RSS | closures | 6 | 107.39 MiB | 107.33 MiB | -0.1% | within band |
| check | collections | 6 | 12.94 ms | 12.75 ms | -1.4% | within band |
| check RSS | collections | 6 | 7.80 MiB | 7.92 MiB | +1.5% | within band |
| build + run | collections | 6 | 397.98 ms | 390.96 ms | -1.8% | within band |
| build + run RSS | collections | 6 | 107.45 MiB | 107.41 MiB | -0.0% | within band |
| check | multimodule | 6 | 12.74 ms | 13.07 ms | +2.6% | within band |
| check RSS | multimodule | 6 | 8.02 MiB | 8.18 MiB | +1.9% | within band |
| build + run | multimodule | 6 | 295.82 ms | 267.40 ms | -9.6% | within band |
| build + run RSS | multimodule | 6 | 98.66 MiB | 98.66 MiB | +0.0% | within band |
| check | nested_loops | 6 | 10.79 ms | 10.04 ms | -7.0% | within band |
| check RSS | nested_loops | 6 | 7.80 MiB | 7.92 MiB | +1.6% | within band |
| build + run | nested_loops | 6 | 216.92 ms | 230.68 ms | +6.3% | within band |
| build + run RSS | nested_loops | 6 | 102.97 MiB | 102.90 MiB | -0.1% | within band |
| check | objects | 6 | 9.05 ms | 9.34 ms | +3.2% | within band |
| check RSS | objects | 6 | 7.77 MiB | 7.91 MiB | +1.8% | within band |
| build + run | objects | 6 | 248.96 ms | 246.35 ms | -1.1% | within band |
| build + run RSS | objects | 6 | 106.80 MiB | 106.80 MiB | -0.0% | within band |
| check | primes | 6 | 9.06 ms | 9.46 ms | +4.4% | within band |
| check RSS | primes | 6 | 7.81 MiB | 7.97 MiB | +2.0% | within band |
| build + run | primes | 6 | 227.72 ms | 235.00 ms | +3.2% | within band |
| build + run RSS | primes | 6 | 104.12 MiB | 104.13 MiB | +0.0% | within band |
| check | startup | 6 | 8.85 ms | 9.06 ms | +2.3% | within band |
| check RSS | startup | 6 | 7.62 MiB | 7.75 MiB | +1.6% | within band |
| build + run | startup | 6 | 214.04 ms | 214.49 ms | +0.2% | within band |
| build + run RSS | startup | 6 | 95.95 MiB | 96.11 MiB | +0.2% | within band |
| check | switch_dispatch | 6 | 8.71 ms | 8.70 ms | -0.0% | within band |
| check RSS | switch_dispatch | 6 | 7.77 MiB | 7.88 MiB | +1.3% | within band |
| build + run | switch_dispatch | 6 | 225.37 ms | 225.08 ms | -0.1% | within band |
| build + run RSS | switch_dispatch | 6 | 101.41 MiB | 101.59 MiB | +0.2% | within band |
| check | type_contracts | 6 | 10.71 ms | 10.40 ms | -2.9% | within band |
| check RSS | type_contracts | 6 | 8.13 MiB | 8.23 MiB | +1.2% | within band |
| build + run | type_contracts | 6 | 228.11 ms | 225.03 ms | -1.4% | within band |
| build + run RSS | type_contracts | 6 | 102.26 MiB | 102.30 MiB | +0.0% | within band |
| check | type_heavy | 6 | 17.61 ms | 12.05 ms | -31.6% | review |
| check RSS | type_heavy | 6 | 12.56 MiB | 12.55 MiB | -0.1% | within band |
| build + run | type_heavy | 6 | 605.12 ms | 568.35 ms | -6.1% | within band |
| build + run RSS | type_heavy | 6 | 156.87 MiB | 155.88 MiB | -0.6% | within band |
| check | typed_callbacks | 6 | 14.82 ms | 14.17 ms | -4.4% | within band |
| check RSS | typed_callbacks | 6 | 7.80 MiB | 7.94 MiB | +1.8% | within band |
| build + run | typed_callbacks | 6 | 388.21 ms | 376.82 ms | -2.9% | within band |
| build + run RSS | typed_callbacks | 6 | 106.37 MiB | 106.58 MiB | +0.2% | within band |
| check | unicode | 6 | 17.49 ms | 17.35 ms | -0.8% | within band |
| check RSS | unicode | 6 | 7.73 MiB | 7.89 MiB | +2.0% | within band |
| build + run | unicode | 6 | 241.18 ms | 254.45 ms | +5.5% | within band |
| build + run RSS | unicode | 6 | 104.12 MiB | 103.84 MiB | -0.3% | within band |
| phases | check/check | 8 | 2.23 ms | 2.10 ms | -5.7% | within band |
| phases | evaluate/session | 8 | 7.61 ms | 7.66 ms | +0.6% | within band |
| phases | gui/session | 8 | 10.92 ms | 12.07 ms | +10.5% | review |
| phases | native/check | 8 | 76.96 µs | 81.54 µs | +6.0% | within band |
| phases | native/native_build | 8 | 114.30 ms | 129.74 ms | +13.5% | review |
| phases | native/v2/first-launch | 8 | 99.49 ms | 98.76 ms | -0.7% | within band |
| phases | native/v2/repeat-launch | 8 | 3.97 ms | 4.34 ms | +9.3% | within band |
| phases | native/v2/kernel-16 | 8 | 12.76 ms | 13.42 ms | +5.1% | within band |
| phases | science/session | 8 | 7.60 ms | 7.71 ms | +1.4% | within band |
| phases | services/session | 8 | 7.88 ms | 8.24 ms | +4.5% | within band |
| native | nested_loops | 6 | 1.63 ms | 1.55 ms | -4.8% | within band |
| native | primes | 6 | 2.56 ms | 2.52 ms | -1.5% | within band |
| native | switch_dispatch | 6 | 1.46 ms | 1.40 ms | -3.7% | within band |
| native | type_heavy | 6 | 1.51 ms | 1.63 ms | +7.9% | within band |
| native | typed_callbacks | 6 | 1.62 ms | 1.54 ms | -4.7% | within band |
| native | prime_limit | 6 | 45.50 ms | 45.00 ms | -1.1% | within band |
| native | actors 1024 | 6 | 3.22 ms | 3.00 ms | -6.6% | within band |
| native | actors 8192 | 6 | 7.03 ms | 6.98 ms | -0.8% | within band |
| native | actors 32768 | 6 | 23.36 ms | 23.34 ms | -0.1% | within band |
| native | spectral 100 | 6 | 3.20 ms | 2.93 ms | -8.4% | within band |
| native | spectral 5500 | 6 | 1.37 s | 1.37 s | +0.1% | within band |
| native | nbody 1000 | 6 | 2.78 ms | 2.45 ms | -11.9% | review |
| native | nbody 5000000 | 6 | 198.57 ms | 198.56 ms | -0.0% | within band |
| native | fannkuch 7 | 6 | 2.51 ms | 2.67 ms | +6.5% | within band |
| native | fannkuch 10 | 6 | 99.91 ms | 99.94 ms | +0.0% | within band |
| text | search | 16 | 16.17 µs | 15.43 µs | -4.6% | within band |
| text | preview | 16 | 42.75 ns | 43.19 ns | +1.0% | within band |
| text | preview16 | 16 | 41.08 ns | 41.21 ns | +0.3% | within band |
| text | preview64 | 16 | 41.52 ns | 40.81 ns | -1.7% | within band |
| text | suffix | 16 | 33.47 ns | 34.40 ns | +2.8% | within band |
| text | word | 16 | 201.24 ns | 200.78 ns | -0.2% | within band |
| text | word_back | 16 | 331.46 ns | 333.79 ns | +0.7% | within band |
| text | header | 16 | 32.33 ns | 31.32 ns | -3.1% | within band |
| text | trim | 16 | 8.91 ns | 8.88 ns | -0.4% | within band |
| text | greeting | 16 | 119.25 ns | 120.63 ns | +1.2% | within band |
| text | trim_spaces | 16 | 32.95 ns | 32.66 ns | -0.9% | within band |
| text | paragraph | 16 | 12.69 µs | 12.73 µs | +0.3% | within band |
| text | full_slice | 16 | 216.39 ns | 216.40 ns | +0.0% | within band |
| text | tiny | 16 | 46.95 ns | 51.30 ns | +9.3% | within band |
| text | mixed | 16 | 39.90 ns | 40.87 ns | +2.4% | within band |
| text | unicode_front | 16 | 42.34 ns | 43.46 ns | +2.6% | within band |
| text | unicode_end | 16 | 43.81 ns | 45.31 ns | +3.4% | within band |
| text | unicode_middle | 16 | 1.07 µs | 1.07 µs | +0.0% | within band |
| text | unicode_far | 16 | 838.67 ns | 838.60 ns | -0.0% | within band |
| collections | drain_1024 | 16 | 6.31 ns | 6.14 ns | -2.6% | within band |
| collections | drain_4096 | 16 | 6.12 ns | 5.74 ns | -6.2% | within band |
| collections | drain_8192 | 16 | 6.07 ns | 6.07 ns | -0.0% | within band |
| collections | rotate_4 | 16 | 9.63 ns | 9.51 ns | -1.2% | within band |
| collections | rotate_1024 | 16 | 9.63 ns | 9.70 ns | +0.7% | within band |
| collections | index | 16 | 6.20 ns | 6.27 ns | +1.2% | within band |
| collections | stack | 16 | 9.00 ns | 9.04 ns | +0.4% | within band |
| collections | slice | 16 | 3.19 µs | 3.21 µs | +0.5% | within band |
| collections | int_unique | 16 | 50.77 µs | 54.68 µs | +7.7% | within band |
| collections | int_four | 16 | 3.66 µs | 3.65 µs | -0.3% | within band |
| collections | split_lines | 16 | 4.34 µs | 4.34 µs | +0.2% | within band |
| collections | readme_lines | 16 | 2.70 µs | 2.67 µs | -1.2% | within band |
| collections | line_pipeline | 16 | 13.21 µs | 13.21 µs | +0.0% | within band |
| collections | ids_16_16 | 16 | 469.96 ns | 475.62 ns | +1.2% | within band |
| collections | ids_4096_1 | 16 | 10.34 µs | 10.21 µs | -1.2% | within band |
| collections | ids_4096_4 | 16 | 33.22 µs | 32.96 µs | -0.8% | within band |
| collections | ids_4096_8 | 16 | 43.74 µs | 39.65 µs | -9.4% | within band |
| collections | ids_4096_128 | 16 | 51.81 µs | 47.81 µs | -7.7% | within band |
| collections | ids_1024_1024 | 16 | 15.03 µs | 16.51 µs | +9.8% | within band |
| collections | ids_4096_4096 | 16 | 61.42 µs | 63.62 µs | +3.6% | within band |
| collections | ids_8192_8192 | 16 | 232.04 µs | 237.21 µs | +2.2% | within band |
| arrays | native_process | 13 | 21.16 ms | 21.14 ms | -0.1% | within band |
| arrays | wasm_call | 13 | 35.60 ms | 35.50 ms | -0.3% | within band |
| arrays | records | 13 | 8.34 ms | 8.84 ms | +5.9% | within band |
| arrays | repeated | 13 | 8.13 ms | 8.42 ms | +3.5% | within band |
| arrays | interfaces | 13 | 9.05 ms | 9.32 ms | +3.0% | within band |
| arrays | functions | 13 | 8.71 ms | 8.93 ms | +2.5% | within band |
| Wasm | wave grid | 10 | 82.03 µs | 81.11 µs | -1.1% | within band |
| proxy | 2 B x 1 p95 | 6 | 161.71 µs | 162.79 µs | +0.7% | within band |
| proxy | 2 B x 1 per request | 6 | 149.35 µs | 148.76 µs | -0.4% | within band |
| proxy | 2 B x 1 CPU | 6 | 54.10 µs | 51.48 µs | -4.8% | within band |
| proxy | 2 B x 3 p95 | 6 | 388.42 µs | 381.23 µs | -1.9% | within band |
| proxy | 2 B x 3 per request | 6 | 103.55 µs | 101.84 µs | -1.7% | within band |
| proxy | 2 B x 3 CPU | 6 | 54.51 µs | 51.53 µs | -5.5% | within band |
| proxy | 131072 B x 1 p95 | 6 | 222.02 µs | 219.69 µs | -1.1% | within band |
| proxy | 131072 B x 1 per request | 6 | 206.52 µs | 201.46 µs | -2.4% | within band |
| proxy | 131072 B x 1 CPU | 6 | 136.19 µs | 127.96 µs | -6.0% | within band |
| proxy | 131072 B x 3 p95 | 6 | 480.40 µs | 470.17 µs | -2.1% | within band |
| proxy | 131072 B x 3 per request | 6 | 145.32 µs | 135.80 µs | -6.5% | within band |
| proxy | 131072 B x 3 CPU | 6 | 150.57 µs | 137.80 µs | -8.5% | within band |
| HTTP | response | 6 | 1.55 µs | 1.38 µs | -11.4% | improved |
| HTTP | direct | 6 | 1.51 µs | 202.41 ns | -86.6% | improved |
| geometry | startup | 6 | 2.51 ms | 2.74 ms | +9.2% | within band |
| geometry | orientation | 6 | 14.94 ns | 14.97 ns | +0.2% | within band |
| desktop | geometry wall | 5 | 5.29 ms | 6.25 ms | +18.3% | review |
| desktop | gui wall | 5 | 7.13 ms | 7.97 ms | +11.8% | regression |
| desktop | window_16 wall | 5 | 233.31 ms | 233.36 ms | +0.0% | within band |
| desktop | window_16 first_layout | 5 | 102.29 ms | 100.27 ms | -2.0% | within band |
| desktop | window_16 layout_pass | 5 | 342.92 µs | 344.88 µs | +0.6% | within band |
| desktop | window_256 wall | 5 | 233.44 ms | 250.14 ms | +7.2% | within band |
| desktop | window_256 first_layout | 5 | 103.01 ms | 104.28 ms | +1.2% | within band |
| desktop | window_256 layout_pass | 5 | 1.10 ms | 1.07 ms | -2.1% | within band |
| arithmetic | add | 6 | 14.35 ms | 14.31 ms | -0.2% | within band |
| arithmetic | subtract | 6 | 13.71 ms | 13.72 ms | +0.0% | within band |
| arithmetic | multiply | 6 | 18.86 ms | 18.92 ms | +0.3% | within band |
| arithmetic | remainder | 6 | 33.90 ms | 33.82 ms | -0.2% | within band |
| algorithms | Bubble | 12 | 613.33 µs | 613.17 µs | -0.0% | within band |
| algorithms | Insertion | 12 | 78.94 µs | 79.06 µs | +0.2% | within band |
| algorithms | Selection | 12 | 193.23 µs | 192.96 µs | -0.1% | within band |
| algorithms | Shell | 12 | 3.26 ms | 3.25 ms | -0.3% | within band |
| algorithms | Merge | 12 | 1.85 ms | 1.82 ms | -1.5% | within band |
| algorithms | Heap | 12 | 980.17 µs | 982.83 µs | +0.3% | within band |
| algorithms | Linear search | 12 | 415.83 µs | 414.33 µs | -0.4% | within band |
| algorithms | Binary search | 12 | 678.08 µs | 674.54 µs | -0.5% | within band |
| algorithms | Prefix scan | 12 | 75.71 µs | 75.35 µs | -0.5% | within band |
| algorithms | Branch | 12 | 49.75 µs | 49.62 µs | -0.3% | within band |
| algorithms | GCD | 12 | 3.21 ms | 3.21 ms | -0.1% | within band |
| algorithms | Float polynomial | 12 | 154.79 µs | 155.04 µs | +0.2% | within band |
| algorithms | Counting | 12 | 29.65 µs | 30.10 µs | +1.5% | within band |
| algorithms | Quicksort | 12 | 1.23 ms | 1.22 ms | -0.8% | within band |
| digits | training | 6 | 27.72 ms | 27.51 ms | -0.8% | within band |
| digits | fine tuning | 6 | 11.10 ms | 11.00 ms | -0.8% | within band |
| digits | inference | 6 | 12.17 ms | 12.12 ms | -0.4% | within band |

## Follow-up on the five slower medians

The first pass measured the desktop builds in separate blocks. Its GUI timer result crossed the regression threshold. The [follow-up](recheck.json) kept both compiler binaries and checked outputs. Each side has 30 samples. CLI and phase runs alternated order each pair. Desktop runs used fresh builds, alternating order across six pairs of five measurements, with two warmups per block. The desktop times include process startup, measurement tools and temporary file handling. The initial run overlapped with local tests during part of the CLI suite. Review the two runs separately.

| Workload | Base | Candidate | Change |
|---|---:|---:|---:|
| check / closures | 10.67 ms | 10.48 ms | -1.8% |
| phases / gui/session | 7.82 ms | 7.94 ms | +1.6% |
| phases / native/native_build | 109.25 ms | 105.58 ms | -3.4% |
| desktop / geometry wall | 5.68 ms | 5.37 ms | -5.5% |
| desktop / gui wall | 7.12 ms | 7.09 ms | -0.4% |
