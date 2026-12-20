# Pull request benchmark comparison

Base `3fe995a2258a` and candidate `deb2c96ca814` on Linux-7.0.0-1024-azure-x86_64-with-glibc2.43.

Negative changes mean less time or memory. The review band is ±10%. Changes outside the band with overlapping sample ranges need a repeat. A regression requires every candidate sample to exceed every base sample.

![Changes by group](groups.png)

![Largest changes](changes.png)

[Raw samples](results.json)

| Group | Workload | Samples per build | Base median | PR median | Change | Finding |
|---|---|---:|---:|---:|---:|---|
| check | closures | 6 | 2.19 ms | 2.22 ms | +1.4% | within band |
| check RSS | closures | 6 | 5.55 MiB | 5.62 MiB | +1.2% | within band |
| build + run | closures | 6 | 158.27 ms | 144.56 ms | -8.7% | within band |
| build + run RSS | closures | 6 | 116.30 MiB | 115.83 MiB | -0.4% | within band |
| check | collections | 6 | 2.29 ms | 2.29 ms | -0.1% | within band |
| check RSS | collections | 6 | 5.44 MiB | 5.47 MiB | +0.6% | within band |
| build + run | collections | 6 | 138.89 ms | 126.72 ms | -8.8% | within band |
| build + run RSS | collections | 6 | 117.82 MiB | 116.68 MiB | -1.0% | within band |
| check | multimodule | 6 | 2.32 ms | 2.37 ms | +2.4% | within band |
| check RSS | multimodule | 6 | 6.19 MiB | 6.11 MiB | -1.3% | within band |
| build + run | multimodule | 6 | 104.37 ms | 79.75 ms | -23.6% | improved |
| build + run RSS | multimodule | 6 | 108.96 MiB | 99.45 MiB | -8.7% | within band |
| check | nested_loops | 6 | 2.20 ms | 2.20 ms | +0.1% | within band |
| check RSS | nested_loops | 6 | 5.48 MiB | 5.49 MiB | +0.3% | within band |
| build + run | nested_loops | 6 | 113.47 ms | 90.18 ms | -20.5% | improved |
| build + run RSS | nested_loops | 6 | 111.90 MiB | 102.52 MiB | -8.4% | within band |
| check | objects | 6 | 2.24 ms | 2.26 ms | +0.9% | within band |
| check RSS | objects | 6 | 5.47 MiB | 5.58 MiB | +1.9% | within band |
| build + run | objects | 6 | 139.97 ms | 124.99 ms | -10.7% | improved |
| build + run RSS | objects | 6 | 113.86 MiB | 112.28 MiB | -1.4% | within band |
| check | primes | 6 | 2.25 ms | 2.32 ms | +2.8% | within band |
| check RSS | primes | 6 | 5.39 MiB | 5.55 MiB | +3.0% | within band |
| build + run | primes | 6 | 129.22 ms | 104.31 ms | -19.3% | improved |
| build + run RSS | primes | 6 | 112.94 MiB | 104.93 MiB | -7.1% | within band |
| check | startup | 6 | 2.14 ms | 2.18 ms | +1.9% | within band |
| check RSS | startup | 6 | 5.37 MiB | 5.46 MiB | +1.7% | within band |
| build + run | startup | 6 | 98.93 ms | 72.83 ms | -26.4% | improved |
| build + run RSS | startup | 6 | 105.24 MiB | 90.17 MiB | -14.3% | improved |
| check | switch_dispatch | 6 | 2.31 ms | 2.34 ms | +1.2% | within band |
| check RSS | switch_dispatch | 6 | 5.53 MiB | 5.45 MiB | -1.5% | within band |
| build + run | switch_dispatch | 6 | 113.24 ms | 88.50 ms | -21.9% | improved |
| build + run RSS | switch_dispatch | 6 | 109.59 MiB | 100.06 MiB | -8.7% | within band |
| check | type_contracts | 6 | 2.42 ms | 2.40 ms | -0.9% | within band |
| check RSS | type_contracts | 6 | 6.38 MiB | 6.33 MiB | -0.9% | within band |
| build + run | type_contracts | 6 | 108.18 ms | 83.96 ms | -22.4% | improved |
| build + run RSS | type_contracts | 6 | 110.84 MiB | 102.89 MiB | -7.2% | within band |
| check | type_heavy | 6 | 6.68 ms | 6.71 ms | +0.4% | within band |
| check RSS | type_heavy | 6 | 9.10 MiB | 9.14 MiB | +0.4% | within band |
| build + run | type_heavy | 6 | 683.64 ms | 660.43 ms | -3.4% | within band |
| build + run RSS | type_heavy | 6 | 164.00 MiB | 163.45 MiB | -0.3% | within band |
| check | typed_callbacks | 6 | 2.20 ms | 2.21 ms | +0.0% | within band |
| check RSS | typed_callbacks | 6 | 5.44 MiB | 5.50 MiB | +1.0% | within band |
| build + run | typed_callbacks | 6 | 129.50 ms | 116.81 ms | -9.8% | within band |
| build + run RSS | typed_callbacks | 6 | 116.38 MiB | 114.76 MiB | -1.4% | within band |
| check | unicode | 6 | 2.34 ms | 2.31 ms | -1.3% | within band |
| check RSS | unicode | 6 | 5.41 MiB | 5.46 MiB | +0.8% | within band |
| build + run | unicode | 6 | 120.34 ms | 94.60 ms | -21.4% | improved |
| build + run RSS | unicode | 6 | 111.21 MiB | 107.28 MiB | -3.5% | within band |
| phases | check/check | 8 | 3.85 ms | 3.93 ms | +2.1% | within band |
| phases | evaluate/session | 8 | 1.66 ms | 1.62 ms | -1.9% | within band |
| phases | gui/session | 8 | 1.64 ms | 1.67 ms | +2.1% | within band |
| phases | native/check | 8 | 115.33 µs | 124.33 µs | +7.8% | within band |
| phases | native/native_build | 8 | 123.49 ms | 97.53 ms | -21.0% | improved |
| phases | native/v2/first-launch | 8 | 3.05 ms | 2.94 ms | -3.6% | within band |
| phases | native/v2/repeat-launch | 8 | 2.75 ms | 2.74 ms | -0.5% | within band |
| phases | native/v2/kernel-16 | 8 | 31.67 ms | 31.64 ms | -0.1% | within band |
| phases | science/session | 8 | 1.56 ms | 1.62 ms | +3.6% | within band |
| phases | services/session | 8 | 1.54 ms | 1.53 ms | -0.1% | within band |
| native | nested_loops | 6 | 720.94 µs | 715.82 µs | -0.7% | within band |
| native | primes | 6 | 2.72 ms | 2.72 ms | +0.0% | within band |
| native | switch_dispatch | 6 | 717.30 µs | 717.53 µs | +0.0% | within band |
| native | type_heavy | 6 | 721.32 µs | 719.68 µs | -0.2% | within band |
| native | typed_callbacks | 6 | 787.25 µs | 796.06 µs | +1.1% | within band |
| native | prime_limit | 6 | 121.76 ms | 121.73 ms | -0.0% | within band |
| native | actors 1024 | 6 | 2.07 ms | 2.08 ms | +0.5% | within band |
| native | actors 8192 | 6 | 11.46 ms | 11.44 ms | -0.2% | within band |
| native | actors 32768 | 6 | 40.30 ms | 40.29 ms | -0.0% | within band |
| native | spectral 100 | 6 | 2.11 ms | 2.16 ms | +2.3% | within band |
| native | spectral 5500 | 6 | 3.60 s | 3.78 s | +5.0% | within band |
| native | nbody 1000 | 6 | 806.29 µs | 809.11 µs | +0.3% | within band |
| native | nbody 5000000 | 6 | 336.13 ms | 335.90 ms | -0.1% | within band |
| native | fannkuch 7 | 6 | 935.19 µs | 935.28 µs | +0.0% | within band |
| native | fannkuch 10 | 6 | 173.29 ms | 175.88 ms | +1.5% | within band |
| text | search | 16 | 7.47 µs | 7.50 µs | +0.4% | within band |
| text | preview | 16 | 47.34 ns | 25.00 ns | -47.2% | improved |
| text | preview16 | 16 | 48.31 ns | 25.61 ns | -47.0% | improved |
| text | preview64 | 16 | 51.53 ns | 24.58 ns | -52.3% | improved |
| text | suffix | 16 | 36.89 ns | 22.15 ns | -40.0% | improved |
| text | word | 16 | 295.14 ns | 274.13 ns | -7.1% | within band |
| text | word_back | 16 | 631.71 ns | 622.51 ns | -1.5% | within band |
| text | header | 16 | 32.00 ns | 11.89 ns | -62.8% | improved |
| text | trim | 16 | 16.50 ns | 12.13 ns | -26.5% | improved |
| text | greeting | 16 | 154.69 ns | 38.87 ns | -74.9% | improved |
| text | trim_spaces | 16 | 35.31 ns | 20.93 ns | -40.7% | improved |
| text | paragraph | 16 | 6.64 µs | 115.06 ns | -98.3% | improved |
| text | full_slice | 16 | 116.61 ns | 116.49 ns | -0.1% | within band |
| text | tiny | 16 | 45.50 ns | 28.78 ns | -36.8% | improved |
| text | mixed | 16 | 45.02 ns | 25.93 ns | -42.4% | improved |
| text | unicode_front | 16 | 53.59 ns | 26.81 ns | -50.0% | improved |
| text | unicode_end | 16 | 52.68 ns | 29.75 ns | -43.5% | improved |
| text | unicode_middle | 16 | 1.70 µs | 1.68 µs | -1.1% | within band |
| text | unicode_far | 16 | 1.23 µs | 1.21 µs | -2.1% | within band |
| collections | drain_1024 | 16 | 14.84 ns | 12.24 ns | -17.5% | review |
| collections | drain_4096 | 16 | 13.81 ns | 11.66 ns | -15.5% | review |
| collections | drain_8192 | 16 | 14.07 ns | 11.04 ns | -21.6% | review |
| collections | rotate_4 | 16 | 19.82 ns | 15.37 ns | -22.5% | review |
| collections | rotate_1024 | 16 | 19.26 ns | 15.41 ns | -20.0% | review |
| collections | index | 16 | 13.60 ns | 10.68 ns | -21.5% | review |
| collections | stack | 16 | 20.11 ns | 17.06 ns | -15.2% | review |
| collections | slice | 16 | 34.92 ns | 35.79 ns | +2.5% | within band |
| collections | int_unique | 16 | 127.73 µs | 126.42 µs | -1.0% | within band |
| collections | int_four | 16 | 4.23 µs | 4.82 µs | +14.0% | review |
| collections | split_lines | 16 | 2.35 µs | 2.51 µs | +6.9% | within band |
| collections | readme_lines | 16 | 2.52 µs | 2.63 µs | +4.5% | within band |
| collections | line_pipeline | 16 | 9.16 µs | 8.12 µs | -11.4% | improved |
| collections | ids_16_16 | 16 | 690.35 ns | 750.76 ns | +8.8% | within band |
| collections | ids_4096_1 | 16 | 10.88 µs | 7.31 µs | -32.8% | improved |
| collections | ids_4096_4 | 16 | 17.99 µs | 19.74 µs | +9.8% | within band |
| collections | ids_4096_8 | 16 | 19.29 µs | 20.78 µs | +7.7% | within band |
| collections | ids_4096_128 | 16 | 43.25 µs | 41.39 µs | -4.3% | within band |
| collections | ids_1024_1024 | 16 | 31.87 µs | 31.97 µs | +0.3% | within band |
| collections | ids_4096_4096 | 16 | 197.80 µs | 198.24 µs | +0.2% | within band |
| collections | ids_8192_8192 | 16 | 746.38 µs | 758.29 µs | +1.6% | within band |
| arrays | native_process | 13 | 36.69 ms | 22.69 ms | -38.1% | improved |
| arrays | wasm_call | 13 | 63.92 ms | 25.18 ms | -60.6% | improved |
| arrays | records | 13 | 8.91 ms | 9.02 ms | +1.2% | within band |
| arrays | repeated | 13 | 8.80 ms | 8.73 ms | -0.7% | within band |
| arrays | interfaces | 13 | 11.46 ms | 11.34 ms | -1.0% | within band |
| arrays | functions | 13 | 10.57 ms | 10.38 ms | -1.8% | within band |
| Wasm | wave grid | 10 | 179.80 µs | 180.66 µs | +0.5% | within band |
| proxy | 2 B x 1 p95 | 6 | 418.69 µs | 415.03 µs | -0.9% | within band |
| proxy | 2 B x 1 per request | 6 | 385.76 µs | 385.76 µs | +0.0% | within band |
| proxy | 2 B x 1 CPU | 6 | 165.14 µs | 167.12 µs | +1.2% | within band |
| proxy | 2 B x 3 p95 | 6 | 1.10 ms | 1.10 ms | +0.3% | within band |
| proxy | 2 B x 3 per request | 6 | 321.41 µs | 322.95 µs | +0.5% | within band |
| proxy | 2 B x 3 CPU | 6 | 186.38 µs | 187.81 µs | +0.8% | within band |
| proxy | 131072 B x 1 p95 | 6 | 517.01 µs | 517.02 µs | +0.0% | within band |
| proxy | 131072 B x 1 per request | 6 | 483.63 µs | 481.08 µs | -0.5% | within band |
| proxy | 131072 B x 1 CPU | 6 | 245.42 µs | 248.47 µs | +1.2% | within band |
| proxy | 131072 B x 3 p95 | 6 | 1.34 ms | 1.30 ms | -2.4% | within band |
| proxy | 131072 B x 3 per request | 6 | 394.90 µs | 385.75 µs | -2.3% | within band |
| proxy | 131072 B x 3 CPU | 6 | 313.18 µs | 312.65 µs | -0.2% | within band |
| HTTP | response | 6 | 1.63 µs | 1.65 µs | +1.0% | within band |
| HTTP | direct | 6 | 248.87 ns | 249.38 ns | +0.2% | within band |
| geometry | startup | 6 | 831.15 µs | 822.38 µs | -1.1% | within band |
| geometry | orientation | 6 | 30.71 ns | 25.75 ns | -16.2% | improved |
| desktop | geometry wall | 5 | 2.30 ms | 2.30 ms | -0.0% | within band |
| desktop | gui wall | 5 | 3.13 ms | 3.15 ms | +0.6% | within band |
| desktop | window_16 wall | 5 | 175.96 ms | 174.99 ms | -0.6% | within band |
| desktop | window_16 first_layout | 5 | 60.51 ms | 60.15 ms | -0.6% | within band |
| desktop | window_16 layout_pass | 5 | 612.91 µs | 608.26 µs | -0.8% | within band |
| desktop | window_256 wall | 5 | 182.32 ms | 181.13 ms | -0.6% | within band |
| desktop | window_256 first_layout | 5 | 62.74 ms | 61.77 ms | -1.6% | within band |
| desktop | window_256 layout_pass | 5 | 2.60 ms | 2.61 ms | +0.4% | within band |
| arithmetic | add | 6 | 18.09 ms | 18.14 ms | +0.3% | within band |
| arithmetic | subtract | 6 | 18.73 ms | 18.69 ms | -0.2% | within band |
| arithmetic | multiply | 6 | 22.54 ms | 22.64 ms | +0.4% | within band |
| arithmetic | remainder | 6 | 48.99 ms | 49.67 ms | +1.4% | within band |
