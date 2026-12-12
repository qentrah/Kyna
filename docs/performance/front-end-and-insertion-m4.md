# Checking modules and sorting local arrays on Apple M4

The baseline is Kyna 1.0.18 at `fb10947`. Both CLIs used `cargo build --release --locked -p ky` with rustc 1.98.1 on macOS arm64. [Individual samples and SHA-256 hashes](front-end-and-insertion-m4.json) cover the five compiler cases and all 14 runtime workloads. Negative percentages mean less elapsed time.

## Compiler and SDK

The lexer matches punctuation by leading bytes and gives two-byte operators priority. A file entry now shares tokens between module detection, linking and declaration lookup. The linked program still needs its own scan because the loader rewrites names. The SDK maps runtime source locations directly, avoiding a temporary boxed diagnostic and path copy for every site.

Median milliseconds per fresh `ky check` process, including startup. Each pair ran 16 times in alternating order after two warmups. The locations case rotated three binaries for 21 trials after three warmups. With only the lexer and token reuse changes, that case took 31.943 ms. Direct mapping brought it to 25.970 ms.

| Input | Before | After | Time change |
|---|---:|---:|---:|
| Plain | 12.348 | 9.784 | -20.8% |
| Module | 28.956 | 16.964 | -41.4% |
| Logic | 13.112 | 11.127 | -15.1% |
| Invalid | 11.520 | 9.047 | -21.5% |
| Locations | 43.806 | 25.970 | -40.7% |

To regenerate the UTF-8 inputs, write each of these strings to its own .ky file. The invalid case must fail. The first four cases compared exit status, stdout and stderr byte for byte between builds.

```python
plain = "".join(f"fn calc{i}(x:int):int {{ return (x + {i}) * 2 - 1; }}\n" for i in range(3200))
module = "".join("export " + line for line in plain.splitlines(keepends=True))
logic = "".join(f"fn bool{i}(x:int):bool {{ return x >= {i} && x != 3 || x < 0; }}\n" for i in range(3200))
invalid = plain + "print(calc0(false));\n"
locations = "export fn run(x:int):int { var y=x;\n" + "y=y+2;\n"*12000 + "return y; }\n"
```

## Native execution

Kyna supplies the loops, data generation, timers and checksums in the separate Kyna Labs algorithm study. The Rust emitter recognizes a complete insertion pass over a private integer array only when the initial index equals the stride, the pivot and cursor match and the body has no extra effects. The Rust runtime validates the prefix and stride before writing. Tracing and failed guards use the original checked loop.

At stride one each preceding prefix is sorted. After detecting a displacement of at least 16 elements the runtime searches for the first strictly greater element and moves the suffix with an overlapping copy. Short shifts use direct writes. At larger strides the runtime skips already ordered pairs. The isolated backward shift still accepts unsorted prefixes and cannot assume this ordering.

Median microseconds inside each application, excluding setup and process launch. Each pair ran 20 times in alternating order after one warmup. The random seeds cycled through 910, 99173, 271828 and 2147483646. The other inputs use 4,096 ordered buckets, the reverse of those buckets or four distinct keys. Python checked each weighted sum against an independently sorted list. Both generated applications also passed 320 boundary runs across 16 sizes, five seeds and two algorithms.

| Input | Before | After | Time change |
|---|---:|---:|---:|
| Insertion, 1,536 random | 109.938 | 69.896 | -36.4% |
| Insertion, ordered | 1.229 | 0.604 | -50.9% |
| Insertion, reversed | 248.667 | 106.166 | -57.3% |
| Insertion, four keys | 82.250 | 54.166 | -34.1% |
| Shell, 32,768 random | 2,869.479 | 2,826.479 | -1.5% |
| Shell, ordered | 344.479 | 151.562 | -56.0% |
| Shell, reversed | 407.229 | 217.063 | -46.7% |
| Shell, four keys | 805.583 | 520.896 | -35.3% |

The first experiment searched the entire prefix even on short shifts. Random Shell sort slowed about 10%, so that version was discarded. The final random Shell difference is small. Across the other 12 workloads, median changes ranged from -0.8% for branching to +1.4% for GCD. Quicksort took 0.7% longer. These small differences do not establish a repeatable change. The algorithm executable was byte-identical before and after the SDK location change. A separate Kyna digit-training run reproduced all 2,410 stored fine-tuned weights exactly.
