# Pull request benchmark comparison

Base `5249bb27a926` and candidate `0553dc8789e0` on macOS-27.2.1-arm64-arm-64bit-Mach-O.

The compiler, SDK, runtime and template sources are identical. The baseline CLI is the release binary verified against the hashes in [the previous comparison](../112/results.json). The candidate was built separately after merging main. Both builds ran the same revised README input. The short-input fallback and documentation checks were developed during this run. The generated text program for this README was verified byte-for-byte identical before and after that change.

All 165 measurements passed the regression threshold. The initial spectral norm run at size 100 had an 11.3% slower median with overlapping sample ranges. A [30-sample repeat per build](recheck.json) measured 1.798 ms and 1.800 ms, a 0.1% difference. These control measurements do not establish a compiler speedup.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 8.54 ms | 8.34 ms | -2.3% | within band |
| check RSS | closures | 6 | 7.92 MiB | 7.92 MiB | +0.0% | within band |
| build + run | closures | 6 | 251.34 ms | 268.75 ms | +6.9% | within band |
| build + run RSS | closures | 6 | 107.35 MiB | 107.37 MiB | +0.0% | within band |
| check | collections | 6 | 8.21 ms | 8.08 ms | -1.6% | within band |
| check RSS | collections | 6 | 7.90 MiB | 7.92 MiB | +0.3% | within band |
| build + run | collections | 6 | 371.00 ms | 372.83 ms | +0.5% | within band |
| build + run RSS | collections | 6 | 107.27 MiB | 107.39 MiB | +0.1% | within band |
| check | multimodule | 6 | 8.22 ms | 8.06 ms | -2.0% | within band |
| check RSS | multimodule | 6 | 8.12 MiB | 8.16 MiB | +0.4% | within band |
| build + run | multimodule | 6 | 232.39 ms | 231.33 ms | -0.5% | within band |
| build + run RSS | multimodule | 6 | 98.24 MiB | 98.30 MiB | +0.1% | within band |
| check | nested_loops | 6 | 8.14 ms | 8.05 ms | -1.1% | within band |
| check RSS | nested_loops | 6 | 7.89 MiB | 7.89 MiB | +0.0% | within band |
| build + run | nested_loops | 6 | 222.53 ms | 232.95 ms | +4.7% | within band |
| build + run RSS | nested_loops | 6 | 102.83 MiB | 102.83 MiB | +0.0% | within band |
| check | objects | 6 | 8.71 ms | 8.55 ms | -1.8% | within band |
| check RSS | objects | 6 | 7.89 MiB | 7.90 MiB | +0.1% | within band |
| build + run | objects | 6 | 255.68 ms | 258.17 ms | +1.0% | within band |
| build + run RSS | objects | 6 | 106.80 MiB | 106.81 MiB | +0.0% | within band |
| check | primes | 6 | 8.21 ms | 8.35 ms | +1.6% | within band |
| check RSS | primes | 6 | 7.91 MiB | 7.91 MiB | +0.0% | within band |
| build + run | primes | 6 | 240.10 ms | 239.43 ms | -0.3% | within band |
| build + run RSS | primes | 6 | 104.14 MiB | 104.14 MiB | +0.0% | within band |
| check | startup | 6 | 7.98 ms | 7.90 ms | -1.1% | within band |
| check RSS | startup | 6 | 7.72 MiB | 7.72 MiB | +0.0% | within band |
| build + run | startup | 6 | 213.83 ms | 215.49 ms | +0.8% | within band |
| build + run RSS | startup | 6 | 95.57 MiB | 95.58 MiB | +0.0% | within band |
| check | switch_dispatch | 6 | 8.24 ms | 8.39 ms | +1.8% | within band |
| check RSS | switch_dispatch | 6 | 7.85 MiB | 7.88 MiB | +0.3% | within band |
| build + run | switch_dispatch | 6 | 230.26 ms | 224.55 ms | -2.5% | within band |
| build + run RSS | switch_dispatch | 6 | 101.42 MiB | 101.48 MiB | +0.1% | within band |
| check | type_contracts | 6 | 9.38 ms | 9.35 ms | -0.3% | within band |
| check RSS | type_contracts | 6 | 8.22 MiB | 8.21 MiB | -0.1% | within band |
| build + run | type_contracts | 6 | 215.99 ms | 212.92 ms | -1.4% | within band |
| build + run RSS | type_contracts | 6 | 102.23 MiB | 102.12 MiB | -0.1% | within band |
| check | type_heavy | 6 | 10.33 ms | 10.40 ms | +0.7% | within band |
| check RSS | type_heavy | 6 | 12.38 MiB | 12.49 MiB | +0.9% | within band |
| build + run | type_heavy | 6 | 489.92 ms | 488.05 ms | -0.4% | within band |
| build + run RSS | type_heavy | 6 | 156.47 MiB | 156.46 MiB | -0.0% | within band |
| check | typed_callbacks | 6 | 8.93 ms | 8.49 ms | -4.9% | within band |
| check RSS | typed_callbacks | 6 | 7.88 MiB | 7.89 MiB | +0.1% | within band |
| build + run | typed_callbacks | 6 | 344.35 ms | 344.23 ms | -0.0% | within band |
| build + run RSS | typed_callbacks | 6 | 106.03 MiB | 106.06 MiB | +0.0% | within band |
| check | unicode | 6 | 8.68 ms | 8.60 ms | -0.9% | within band |
| check RSS | unicode | 6 | 7.86 MiB | 7.88 MiB | +0.2% | within band |
| build + run | unicode | 6 | 225.73 ms | 227.31 ms | +0.7% | within band |
| build + run RSS | unicode | 6 | 104.08 MiB | 104.12 MiB | +0.0% | within band |
| phases | check/check | 8 | 2.06 ms | 2.01 ms | -2.4% | within band |
| phases | evaluate/session | 8 | 7.11 ms | 7.08 ms | -0.3% | within band |
| phases | gui/session | 8 | 6.75 ms | 6.68 ms | -1.1% | within band |
| phases | native/check | 8 | 84.25 µs | 83.63 µs | -0.7% | within band |
| phases | native/native_build | 8 | 100.35 ms | 99.02 ms | -1.3% | within band |
| phases | native/v2/first-launch | 8 | 107.14 ms | 107.45 ms | +0.3% | within band |
| phases | native/v2/repeat-launch | 8 | 5.38 ms | 5.40 ms | +0.3% | within band |
| phases | native/v2/kernel-16 | 8 | 16.00 ms | 16.06 ms | +0.3% | within band |
| phases | science/session | 8 | 7.53 ms | 7.75 ms | +3.0% | within band |
| phases | services/session | 8 | 7.32 ms | 7.55 ms | +3.2% | within band |
| native | nested_loops | 6 | 2.87 ms | 2.95 ms | +2.8% | within band |
| native | primes | 6 | 3.73 ms | 3.68 ms | -1.5% | within band |
| native | switch_dispatch | 6 | 2.86 ms | 2.79 ms | -2.6% | within band |
| native | type_heavy | 6 | 2.40 ms | 2.30 ms | -3.9% | within band |
| native | typed_callbacks | 6 | 2.96 ms | 2.81 ms | -5.3% | within band |
| native | prime_limit | 6 | 40.99 ms | 41.03 ms | +0.1% | within band |
| native | actors 1024 | 6 | 4.24 ms | 4.43 ms | +4.6% | within band |
| native | actors 8192 | 6 | 6.44 ms | 6.66 ms | +3.5% | within band |
| native | actors 32768 | 6 | 21.55 ms | 22.04 ms | +2.3% | within band |
| native | spectral 100 | 6 | 3.47 ms | 3.86 ms | +11.3% | review |
| native | spectral 5500 | 6 | 1.34 s | 1.35 s | +0.4% | within band |
| native | nbody 1000 | 6 | 2.82 ms | 2.63 ms | -6.7% | within band |
| native | nbody 5000000 | 6 | 185.48 ms | 184.94 ms | -0.3% | within band |
| native | fannkuch 7 | 6 | 3.19 ms | 2.80 ms | -12.2% | review |
| native | fannkuch 10 | 6 | 93.11 ms | 92.77 ms | -0.4% | within band |
| text | search | 16 | 12.73 µs | 12.51 µs | -1.7% | within band |
| text | preview | 16 | 39.61 ns | 37.16 ns | -6.2% | within band |
| text | preview16 | 16 | 38.35 ns | 38.08 ns | -0.7% | within band |
| text | preview64 | 16 | 38.21 ns | 38.10 ns | -0.3% | within band |
| text | suffix | 16 | 33.65 ns | 32.53 ns | -3.3% | within band |
| text | word | 16 | 211.90 ns | 210.02 ns | -0.9% | within band |
| text | word_back | 16 | 187.24 ns | 185.51 ns | -0.9% | within band |
| text | header | 16 | 30.12 ns | 30.22 ns | +0.3% | within band |
| text | trim | 16 | 8.37 ns | 8.42 ns | +0.6% | within band |
| text | greeting | 16 | 112.98 ns | 112.98 ns | +0.0% | within band |
| text | trim_spaces | 16 | 31.48 ns | 30.77 ns | -2.2% | within band |
| text | paragraph | 16 | 8.95 µs | 9.06 µs | +1.2% | within band |
| text | full_slice | 16 | 153.73 ns | 155.32 ns | +1.0% | within band |
| text | tiny | 16 | 47.25 ns | 47.04 ns | -0.5% | within band |
| text | mixed | 16 | 39.35 ns | 38.08 ns | -3.2% | within band |
| text | unicode_front | 16 | 43.19 ns | 40.00 ns | -7.4% | within band |
| text | unicode_end | 16 | 43.70 ns | 43.03 ns | -1.5% | within band |
| text | unicode_middle | 16 | 1.02 µs | 1.01 µs | -1.1% | within band |
| text | unicode_far | 16 | 777.36 ns | 770.59 ns | -0.9% | within band |
| collections | drain_1024 | 16 | 5.86 ns | 5.76 ns | -1.7% | within band |
| collections | drain_4096 | 16 | 5.71 ns | 5.67 ns | -0.7% | within band |
| collections | drain_8192 | 16 | 5.51 ns | 5.46 ns | -1.0% | within band |
| collections | rotate_4 | 16 | 8.57 ns | 8.56 ns | -0.2% | within band |
| collections | rotate_1024 | 16 | 8.79 ns | 8.73 ns | -0.7% | within band |
| collections | index | 16 | 5.63 ns | 5.65 ns | +0.4% | within band |
| collections | stack | 16 | 8.29 ns | 8.25 ns | -0.5% | within band |
| collections | slice | 16 | 2.96 µs | 2.97 µs | +0.0% | within band |
| collections | int_unique | 16 | 53.21 µs | 52.35 µs | -1.6% | within band |
| collections | int_four | 16 | 3.30 µs | 3.42 µs | +3.6% | within band |
| collections | split_lines | 16 | 3.65 µs | 3.69 µs | +0.9% | within band |
| collections | readme_lines | 16 | 2.16 µs | 2.18 µs | +1.0% | within band |
| collections | line_pipeline | 16 | 10.24 µs | 10.49 µs | +2.5% | within band |
| collections | ids_16_16 | 16 | 451.27 ns | 455.54 ns | +0.9% | within band |
| collections | ids_4096_1 | 16 | 9.54 µs | 9.63 µs | +0.9% | within band |
| collections | ids_4096_4 | 16 | 30.05 µs | 29.76 µs | -1.0% | within band |
| collections | ids_4096_8 | 16 | 39.53 µs | 40.36 µs | +2.1% | within band |
| collections | ids_4096_128 | 16 | 45.74 µs | 46.15 µs | +0.9% | within band |
| collections | ids_1024_1024 | 16 | 15.81 µs | 15.93 µs | +0.7% | within band |
| collections | ids_4096_4096 | 16 | 61.98 µs | 57.96 µs | -6.5% | within band |
| collections | ids_8192_8192 | 16 | 218.83 µs | 223.73 µs | +2.2% | within band |
| arrays | native_process | 13 | 20.87 ms | 20.75 ms | -0.6% | within band |
| arrays | wasm_call | 13 | 34.34 ms | 34.32 ms | -0.1% | within band |
| arrays | records | 13 | 8.09 ms | 8.10 ms | +0.2% | within band |
| arrays | repeated | 13 | 7.88 ms | 7.83 ms | -0.7% | within band |
| arrays | interfaces | 13 | 8.79 ms | 8.85 ms | +0.7% | within band |
| arrays | functions | 13 | 8.53 ms | 8.42 ms | -1.3% | within band |
| Wasm | wave grid | 10 | 81.04 µs | 80.70 µs | -0.4% | within band |
| proxy | 2 B x 1 p95 | 6 | 156.50 µs | 168.62 µs | +7.7% | within band |
| proxy | 2 B x 1 per request | 6 | 145.26 µs | 149.14 µs | +2.7% | within band |
| proxy | 2 B x 1 CPU | 6 | 52.25 µs | 52.91 µs | +1.3% | within band |
| proxy | 2 B x 3 p95 | 6 | 378.04 µs | 388.46 µs | +2.8% | within band |
| proxy | 2 B x 3 per request | 6 | 102.12 µs | 104.03 µs | +1.9% | within band |
| proxy | 2 B x 3 CPU | 6 | 50.88 µs | 51.19 µs | +0.6% | within band |
| proxy | 131072 B x 1 p95 | 6 | 229.44 µs | 217.33 µs | -5.3% | within band |
| proxy | 131072 B x 1 per request | 6 | 208.92 µs | 202.32 µs | -3.2% | within band |
| proxy | 131072 B x 1 CPU | 6 | 133.33 µs | 132.59 µs | -0.6% | within band |
| proxy | 131072 B x 3 p95 | 6 | 545.94 µs | 520.58 µs | -4.6% | within band |
| proxy | 131072 B x 3 per request | 6 | 152.54 µs | 149.79 µs | -1.8% | within band |
| proxy | 131072 B x 3 CPU | 6 | 148.86 µs | 147.78 µs | -0.7% | within band |
| HTTP | response | 6 | 1.40 µs | 1.40 µs | +0.1% | within band |
| HTTP | direct | 6 | 193.99 ns | 196.11 ns | +1.1% | within band |
| geometry | startup | 6 | 2.70 ms | 2.60 ms | -3.8% | within band |
| geometry | orientation | 6 | 14.98 ns | 14.99 ns | +0.1% | within band |
| desktop | geometry wall | 5 | 8.08 ms | 5.48 ms | -32.2% | review |
| desktop | gui wall | 5 | 10.54 ms | 9.55 ms | -9.4% | within band |
| desktop | window_16 wall | 5 | 283.13 ms | 263.46 ms | -6.9% | within band |
| desktop | window_16 first_layout | 5 | 122.47 ms | 102.17 ms | -16.6% | improved |
| desktop | window_16 layout_pass | 5 | 358.04 µs | 345.92 µs | -3.4% | within band |
| desktop | window_256 wall | 5 | 281.42 ms | 250.49 ms | -11.0% | review |
| desktop | window_256 first_layout | 5 | 116.96 ms | 107.30 ms | -8.3% | within band |
| desktop | window_256 layout_pass | 5 | 1.13 ms | 1.08 ms | -4.3% | within band |
| arithmetic | add | 6 | 12.71 ms | 12.59 ms | -0.9% | within band |
| arithmetic | subtract | 6 | 14.36 ms | 13.53 ms | -5.8% | within band |
| arithmetic | multiply | 6 | 19.55 ms | 19.05 ms | -2.5% | within band |
| arithmetic | remainder | 6 | 31.41 ms | 31.87 ms | +1.4% | within band |
| algorithms | Bubble | 12 | 617.56 µs | 617.23 µs | -0.1% | within band |
| algorithms | Insertion | 12 | 72.48 µs | 72.06 µs | -0.6% | within band |
| algorithms | Selection | 12 | 182.21 µs | 182.71 µs | +0.3% | within band |
| algorithms | Shell | 12 | 3.05 ms | 3.04 ms | -0.4% | within band |
| algorithms | Merge | 12 | 1.72 ms | 1.72 ms | -0.1% | within band |
| algorithms | Heap | 12 | 936.10 µs | 932.69 µs | -0.4% | within band |
| algorithms | Linear search | 12 | 398.90 µs | 396.60 µs | -0.6% | within band |
| algorithms | Binary search | 12 | 616.37 µs | 624.19 µs | +1.3% | within band |
| algorithms | Prefix scan | 12 | 74.62 µs | 74.60 µs | -0.0% | within band |
| algorithms | Branch | 12 | 49.52 µs | 49.65 µs | +0.3% | within band |
| algorithms | GCD | 12 | 2.94 ms | 3.00 ms | +2.0% | within band |
| algorithms | Float polynomial | 12 | 151.40 µs | 152.67 µs | +0.8% | within band |
| algorithms | Counting | 12 | 27.90 µs | 27.19 µs | -2.5% | within band |
| algorithms | Quicksort | 12 | 1.18 ms | 1.20 ms | +2.4% | within band |
| digits | training | 6 | 27.22 ms | 27.37 ms | +0.5% | within band |
| digits | fine tuning | 6 | 10.92 ms | 10.89 ms | -0.3% | within band |
| digits | inference | 6 | 11.97 ms | 12.00 ms | +0.3% | within band |
