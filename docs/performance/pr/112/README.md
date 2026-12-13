# Pull request benchmark comparison

Base `e7fe680889dc` and candidate `d281791046f3` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 8.15 ms | 8.73 ms | +7.1% | within band |
| check RSS | closures | 6 | 7.85 MiB | 7.91 MiB | +0.7% | within band |
| build + run | closures | 6 | 248.50 ms | 249.73 ms | +0.5% | within band |
| build + run RSS | closures | 6 | 107.38 MiB | 107.38 MiB | +0.0% | within band |
| check | collections | 6 | 8.01 ms | 8.25 ms | +3.0% | within band |
| check RSS | collections | 6 | 7.80 MiB | 7.89 MiB | +1.2% | within band |
| build + run | collections | 6 | 376.80 ms | 361.48 ms | -4.1% | within band |
| build + run RSS | collections | 6 | 107.30 MiB | 107.36 MiB | +0.1% | within band |
| check | multimodule | 6 | 8.77 ms | 8.95 ms | +2.1% | within band |
| check RSS | multimodule | 6 | 8.02 MiB | 8.12 MiB | +1.3% | within band |
| build + run | multimodule | 6 | 213.27 ms | 216.64 ms | +1.6% | within band |
| build + run RSS | multimodule | 6 | 98.32 MiB | 98.40 MiB | +0.1% | within band |
| check | nested_loops | 6 | 9.72 ms | 9.00 ms | -7.4% | within band |
| check RSS | nested_loops | 6 | 7.80 MiB | 7.89 MiB | +1.1% | within band |
| build + run | nested_loops | 6 | 225.11 ms | 219.03 ms | -2.7% | within band |
| build + run RSS | nested_loops | 6 | 102.84 MiB | 102.91 MiB | +0.1% | within band |
| check | objects | 6 | 8.06 ms | 8.14 ms | +1.0% | within band |
| check RSS | objects | 6 | 7.76 MiB | 7.90 MiB | +1.8% | within band |
| build + run | objects | 6 | 236.16 ms | 236.16 ms | +0.0% | within band |
| build + run RSS | objects | 6 | 106.79 MiB | 106.80 MiB | +0.0% | within band |
| check | primes | 6 | 8.04 ms | 8.27 ms | +2.9% | within band |
| check RSS | primes | 6 | 7.81 MiB | 7.90 MiB | +1.1% | within band |
| build + run | primes | 6 | 228.49 ms | 228.86 ms | +0.2% | within band |
| build + run RSS | primes | 6 | 104.12 MiB | 104.14 MiB | +0.0% | within band |
| check | startup | 6 | 8.09 ms | 8.13 ms | +0.6% | within band |
| check RSS | startup | 6 | 7.62 MiB | 7.72 MiB | +1.2% | within band |
| build + run | startup | 6 | 213.42 ms | 214.51 ms | +0.5% | within band |
| build + run RSS | startup | 6 | 95.56 MiB | 95.58 MiB | +0.0% | within band |
| check | switch_dispatch | 6 | 8.89 ms | 9.07 ms | +2.0% | within band |
| check RSS | switch_dispatch | 6 | 7.79 MiB | 7.86 MiB | +0.9% | within band |
| build + run | switch_dispatch | 6 | 383.66 ms | 331.02 ms | -13.7% | review |
| build + run RSS | switch_dispatch | 6 | 101.41 MiB | 101.46 MiB | +0.1% | within band |
| check | type_contracts | 6 | 9.70 ms | 10.30 ms | +6.2% | within band |
| check RSS | type_contracts | 6 | 8.12 MiB | 8.22 MiB | +1.2% | within band |
| build + run | type_contracts | 6 | 440.67 ms | 439.98 ms | -0.2% | within band |
| build + run RSS | type_contracts | 6 | 102.14 MiB | 102.20 MiB | +0.1% | within band |
| check | type_heavy | 6 | 10.72 ms | 11.04 ms | +3.0% | within band |
| check RSS | type_heavy | 6 | 12.58 MiB | 12.42 MiB | -1.2% | within band |
| build + run | type_heavy | 6 | 845.48 ms | 801.75 ms | -5.2% | within band |
| build + run RSS | type_heavy | 6 | 156.65 MiB | 156.70 MiB | +0.0% | within band |
| check | typed_callbacks | 6 | 8.64 ms | 8.27 ms | -4.2% | within band |
| check RSS | typed_callbacks | 6 | 7.80 MiB | 7.88 MiB | +1.0% | within band |
| build + run | typed_callbacks | 6 | 611.40 ms | 613.58 ms | +0.4% | within band |
| build + run RSS | typed_callbacks | 6 | 106.03 MiB | 106.05 MiB | +0.0% | within band |
| check | unicode | 6 | 8.39 ms | 8.36 ms | -0.4% | within band |
| check RSS | unicode | 6 | 7.72 MiB | 7.86 MiB | +1.8% | within band |
| build + run | unicode | 6 | 507.27 ms | 513.24 ms | +1.2% | within band |
| build + run RSS | unicode | 6 | 104.07 MiB | 104.11 MiB | +0.0% | within band |
| phases | check/check | 8 | 2.10 ms | 2.18 ms | +3.6% | within band |
| phases | evaluate/session | 8 | 7.34 ms | 7.71 ms | +5.0% | within band |
| phases | gui/session | 8 | 7.25 ms | 7.53 ms | +3.9% | within band |
| phases | native/check | 8 | 85.65 µs | 80.46 µs | -6.1% | within band |
| phases | native/native_build | 8 | 110.00 ms | 112.33 ms | +2.1% | within band |
| phases | native/v2/first-launch | 8 | 99.11 ms | 111.14 ms | +12.1% | review |
| phases | native/v2/repeat-launch | 8 | 3.83 ms | 3.65 ms | -4.5% | within band |
| phases | native/v2/kernel-16 | 8 | 12.37 ms | 12.55 ms | +1.5% | within band |
| phases | science/session | 8 | 7.55 ms | 8.22 ms | +8.9% | within band |
| phases | services/session | 8 | 8.99 ms | 9.90 ms | +10.1% | review |
| native | nested_loops | 6 | 1.67 ms | 1.68 ms | +0.2% | within band |
| native | primes | 6 | 2.43 ms | 2.45 ms | +0.7% | within band |
| native | switch_dispatch | 6 | 2.63 ms | 2.03 ms | -22.7% | review |
| native | type_heavy | 6 | 1.94 ms | 1.84 ms | -5.1% | within band |
| native | typed_callbacks | 6 | 2.44 ms | 3.12 ms | +28.0% | review |
| native | prime_limit | 6 | 53.43 ms | 45.11 ms | -15.6% | review |
| native | actors 1024 | 6 | 2.25 ms | 2.26 ms | +0.2% | within band |
| native | actors 8192 | 6 | 7.30 ms | 7.04 ms | -3.5% | within band |
| native | actors 32768 | 6 | 25.32 ms | 27.75 ms | +9.6% | within band |
| native | spectral 100 | 6 | 4.72 ms | 5.27 ms | +11.6% | review |
| native | spectral 5500 | 6 | 1.37 s | 1.36 s | -0.4% | within band |
| native | nbody 1000 | 6 | 2.75 ms | 2.47 ms | -10.3% | review |
| native | nbody 5000000 | 6 | 193.97 ms | 193.48 ms | -0.3% | within band |
| native | fannkuch 7 | 6 | 2.78 ms | 2.65 ms | -4.7% | within band |
| native | fannkuch 10 | 6 | 95.47 ms | 95.61 ms | +0.2% | within band |
| text | search | 16 | 15.16 µs | 15.09 µs | -0.4% | within band |
| text | preview | 16 | 41.14 ns | 40.80 ns | -0.8% | within band |
| text | preview16 | 16 | 39.78 ns | 39.79 ns | +0.0% | within band |
| text | preview64 | 16 | 38.94 ns | 39.69 ns | +1.9% | within band |
| text | suffix | 16 | 32.76 ns | 33.35 ns | +1.8% | within band |
| text | word | 16 | 196.43 ns | 191.62 ns | -2.4% | within band |
| text | word_back | 16 | 319.35 ns | 317.42 ns | -0.6% | within band |
| text | header | 16 | 31.17 ns | 31.40 ns | +0.7% | within band |
| text | trim | 16 | 8.64 ns | 8.75 ns | +1.2% | within band |
| text | greeting | 16 | 115.17 ns | 116.04 ns | +0.8% | within band |
| text | trim_spaces | 16 | 31.74 ns | 31.49 ns | -0.8% | within band |
| text | paragraph | 16 | 12.45 µs | 12.49 µs | +0.3% | within band |
| text | full_slice | 16 | 211.95 ns | 214.06 ns | +1.0% | within band |
| text | tiny | 16 | 46.20 ns | 46.81 ns | +1.3% | within band |
| text | mixed | 16 | 38.78 ns | 39.52 ns | +1.9% | within band |
| text | unicode_front | 16 | 41.47 ns | 42.49 ns | +2.5% | within band |
| text | unicode_end | 16 | 41.79 ns | 43.37 ns | +3.8% | within band |
| text | unicode_middle | 16 | 1.05 µs | 1.05 µs | +0.0% | within band |
| text | unicode_far | 16 | 814.06 ns | 810.45 ns | -0.4% | within band |
| collections | drain_1024 | 16 | 5.90 ns | 5.90 ns | +0.0% | within band |
| collections | drain_4096 | 16 | 5.72 ns | 5.61 ns | -1.9% | within band |
| collections | drain_8192 | 16 | 5.49 ns | 5.52 ns | +0.6% | within band |
| collections | rotate_4 | 16 | 8.57 ns | 8.61 ns | +0.5% | within band |
| collections | rotate_1024 | 16 | 8.91 ns | 8.96 ns | +0.6% | within band |
| collections | index | 16 | 5.95 ns | 5.96 ns | +0.2% | within band |
| collections | stack | 16 | 8.66 ns | 8.74 ns | +0.9% | within band |
| collections | slice | 16 | 3.09 µs | 3.08 µs | -0.3% | within band |
| collections | int_unique | 16 | 49.32 µs | 54.21 µs | +9.9% | within band |
| collections | int_four | 16 | 3.61 µs | 3.60 µs | -0.3% | within band |
| collections | split_lines | 16 | 4.29 µs | 4.27 µs | -0.4% | within band |
| collections | readme_lines | 16 | 2.60 µs | 2.61 µs | +0.4% | within band |
| collections | line_pipeline | 16 | 12.62 µs | 12.69 µs | +0.6% | within band |
| collections | ids_16_16 | 16 | 464.88 ns | 469.55 ns | +1.0% | within band |
| collections | ids_4096_1 | 16 | 10.02 µs | 10.03 µs | +0.1% | within band |
| collections | ids_4096_4 | 16 | 32.14 µs | 30.49 µs | -5.1% | within band |
| collections | ids_4096_8 | 16 | 43.25 µs | 38.89 µs | -10.1% | review |
| collections | ids_4096_128 | 16 | 48.98 µs | 46.27 µs | -5.6% | within band |
| collections | ids_1024_1024 | 16 | 14.68 µs | 15.96 µs | +8.7% | within band |
| collections | ids_4096_4096 | 16 | 59.81 µs | 61.69 µs | +3.1% | within band |
| collections | ids_8192_8192 | 16 | 223.90 µs | 228.85 µs | +2.2% | within band |
| arrays | native_process | 13 | 20.99 ms | 21.04 ms | +0.2% | within band |
| arrays | wasm_call | 13 | 34.78 ms | 34.80 ms | +0.1% | within band |
| arrays | records | 13 | 7.93 ms | 8.19 ms | +3.3% | within band |
| arrays | repeated | 13 | 7.79 ms | 8.09 ms | +3.9% | within band |
| arrays | interfaces | 13 | 8.67 ms | 8.89 ms | +2.5% | within band |
| arrays | functions | 13 | 8.29 ms | 8.75 ms | +5.5% | within band |
| Wasm | wave grid | 10 | 81.64 µs | 80.79 µs | -1.0% | within band |
| proxy | 2 B x 1 p95 | 6 | 161.73 µs | 161.25 µs | -0.3% | within band |
| proxy | 2 B x 1 per request | 6 | 145.82 µs | 145.23 µs | -0.4% | within band |
| proxy | 2 B x 1 CPU | 6 | 55.89 µs | 53.14 µs | -4.9% | within band |
| proxy | 2 B x 3 p95 | 6 | 525.46 µs | 591.73 µs | +12.6% | review |
| proxy | 2 B x 3 per request | 6 | 127.10 µs | 136.86 µs | +7.7% | within band |
| proxy | 2 B x 3 CPU | 6 | 64.85 µs | 67.17 µs | +3.6% | within band |
| proxy | 131072 B x 1 p95 | 6 | 283.81 µs | 225.42 µs | -20.6% | review |
| proxy | 131072 B x 1 per request | 6 | 215.37 µs | 198.68 µs | -7.8% | within band |
| proxy | 131072 B x 1 CPU | 6 | 137.45 µs | 126.51 µs | -8.0% | within band |
| proxy | 131072 B x 3 p95 | 6 | 525.92 µs | 488.10 µs | -7.2% | within band |
| proxy | 131072 B x 3 per request | 6 | 151.82 µs | 142.04 µs | -6.4% | within band |
| proxy | 131072 B x 3 CPU | 6 | 154.02 µs | 143.70 µs | -6.7% | within band |
| HTTP | response | 6 | 1.58 µs | 1.42 µs | -9.9% | within band |
| HTTP | direct | 6 | 1.45 µs | 202.64 ns | -86.0% | improved |
| geometry | startup | 6 | 2.75 ms | 2.76 ms | +0.7% | within band |
| geometry | orientation | 6 | 14.97 ns | 14.92 ns | -0.4% | within band |
| desktop | geometry wall | 5 | 7.58 ms | 5.62 ms | -25.8% | improved |
| desktop | gui wall | 5 | 11.09 ms | 8.90 ms | -19.7% | review |
| desktop | window_16 wall | 5 | 233.23 ms | 233.21 ms | -0.0% | within band |
| desktop | window_16 first_layout | 5 | 94.39 ms | 102.43 ms | +8.5% | within band |
| desktop | window_16 layout_pass | 5 | 334.08 µs | 330.38 µs | -1.1% | within band |
| desktop | window_256 wall | 5 | 233.25 ms | 233.36 ms | +0.0% | within band |
| desktop | window_256 first_layout | 5 | 94.17 ms | 102.22 ms | +8.6% | within band |
| desktop | window_256 layout_pass | 5 | 1.04 ms | 1.04 ms | +0.3% | within band |
| arithmetic | add | 6 | 12.63 ms | 12.67 ms | +0.3% | within band |
| arithmetic | subtract | 6 | 12.56 ms | 12.42 ms | -1.1% | within band |
| arithmetic | multiply | 6 | 18.46 ms | 18.42 ms | -0.2% | within band |
| arithmetic | remainder | 6 | 31.44 ms | 31.71 ms | +0.9% | within band |
| algorithms | Bubble | 12 | 623.25 µs | 630.69 µs | +1.2% | within band |
| algorithms | Insertion | 12 | 73.54 µs | 71.92 µs | -2.2% | within band |
| algorithms | Selection | 12 | 180.42 µs | 180.33 µs | -0.0% | within band |
| algorithms | Shell | 12 | 3.17 ms | 3.15 ms | -0.6% | within band |
| algorithms | Merge | 12 | 1.72 ms | 1.73 ms | +0.4% | within band |
| algorithms | Heap | 12 | 923.96 µs | 932.27 µs | +0.9% | within band |
| algorithms | Linear search | 12 | 396.13 µs | 391.81 µs | -1.1% | within band |
| algorithms | Binary search | 12 | 631.15 µs | 608.12 µs | -3.6% | within band |
| algorithms | Prefix scan | 12 | 72.42 µs | 71.42 µs | -1.4% | within band |
| algorithms | Branch | 12 | 48.33 µs | 47.02 µs | -2.7% | within band |
| algorithms | GCD | 12 | 2.92 ms | 2.95 ms | +0.8% | within band |
| algorithms | Float polynomial | 12 | 152.92 µs | 151.88 µs | -0.7% | within band |
| algorithms | Counting | 12 | 28.54 µs | 27.38 µs | -4.1% | within band |
| algorithms | Quicksort | 12 | 1.18 ms | 1.19 ms | +0.7% | within band |
| digits | training | 6 | 27.11 ms | 27.19 ms | +0.3% | within band |
| digits | fine tuning | 6 | 10.86 ms | 10.82 ms | -0.4% | within band |
| digits | inference | 6 | 11.96 ms | 11.97 ms | +0.1% | within band |

## Follow-up on the five slower medians

All five first-pass slowdowns above 10% had overlapping ranges. The [repeat measurements](recheck.json) used the same compiler binaries, workloads and output checks with 30 samples per build. The compiler phases and proxy trials alternated order. Native cases used the paired native runner. The largest repeat slowdown was 2.54%. These numbers describe this machine and do not rule out smaller changes.

| Workload | Base | Candidate | Change |
|---|---:|---:|---:|
| phases / services/session | 8.59 ms | 8.81 ms | +2.5% |
| phases / native/v2/first-launch | 104.25 ms | 104.34 ms | +0.1% |
| native / typed_callbacks | 1.47 ms | 1.44 ms | -2.1% |
| native / spectral 100 | 1.79 ms | 1.77 ms | -0.9% |
| proxy / 2 B x 3 p95 | 377.23 µs | 365.15 µs | -3.2% |
