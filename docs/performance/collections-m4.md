# Queues and duplicate removal on Apple M4

Queueing the lines of this repository's README, trimming and lowercasing each line, and removing duplicates took **17.53 µs per pass**, down from **25.52 µs**. Each build returned 91 distinct lines. Reading and splitting the file happened before timing. Both builds include the earlier [UTF-8 changes](text-runtime-m4.md) and the [neural-network compiler changes](neural-rows-m4.md).

## Which algorithms changed

[Issue #83](https://github.com/qentrah/Kyna/issues/83) concerns queue draining. The [queue example](../../examples/standard_library/queue.kyna) uses the same array type as other Kyna programs. Removing the first element from a flat vector moved all remaining values every time. Draining 8,192 entries required 33,550,336 value moves. An application could maintain a separate read index, but the consumed entries would stay live and aliases would still see them.

The runtime uses the circular queue described in [Pat Morin's Open Data Structures](https://opendatastructures.org/versions/edition-0.1d/ods-java/node14.html) via Rust's [VecDeque](https://doc.rust-lang.org/std/collections/struct.VecDeque.html). Front removal advances the shared head. Array slices use a contiguous copy when possible and traverse the logical range if it wraps. The first prototype used element-wise iteration for every copy and slowed ordinary slices. A second prototype periodically compacted a flat vector, which made short queues slower. The chosen version uses the standard ring buffer and copies contiguous segments in bulk. Private native scalar arrays retain their existing layout.

[Issue #84](https://github.com/qentrah/Kyna/issues/84) concerns `unique`. A linear scan for every new string compared 33,550,336 pairs for 8,192 distinct IDs. Sorting before deduplication would lose the first-occurrence order required by the [collection example](../../examples/language/collection_algorithms.kyna).

[Do, Graefe and Naughton](https://arxiv.org/abs/2010.00152) discuss how input order and the number of groups affect duplicate removal. Here the runtime directly compares up to eight distinct keys before switching to a hash set. It borrows string keys, checks exact equality and emits the first occurrence in input order. The eight-key cutoff is a local tuning choice. The hash table's initial reservation is capped at 4,096 entries and grows as needed. Hashing uses additional memory proportional to the number of distinct keys. Short arrays and mixed types retain the general equality path, which can still take quadratic time. Distinct integers also benefit from the new allocation strategy.

An earlier candidate made searching every README line about 4% slower. For one-byte separators the shared runtime now calls Rust’s character splitter. A one-byte UTF-8 separator is always ASCII. Multi-byte separators still use the full string matcher. The final search took 20.16 µs versus 22.66 µs in the [separate text run](collections-text-check-m4.json). That run includes small changes in both directions for unchanged operations, including a 2.2 ns slowdown in the repeated 64-copy preview.

## Measurements

Both native programs were built by `ky build` with rustc 1.98.1, optimization level 2, on macOS arm64. The baseline is `c8df376`, which combines `294beda` with `8bfb7e8`. The candidate changes the shared Rust runtime. No new API or compiler syntax is required. Kyna runs the workloads and records elapsed time. Python builds the programs, alternates execution order and verifies checksums.

Numbers are median nanoseconds per operation after one warmup per build and 16 paired rounds. The ratio is the baseline median divided by the candidate median. Wins count the pairs with less elapsed time. Queue timings include comparing the removed value against its expected position. Duplicate removal timings include the output length check. The input arrays are constructed before timing.

| Workload | Before (ns) | After (ns) | Ratio | Wins |
|---|---:|---:|---:|---:|
| Drain 1,024 entries, per item | 148.15 | 6.61 | 22.41× | 16/16 |
| Drain 4,096 entries, per item | 550.03 | 6.28 | 87.63× | 16/16 |
| Drain 8,192 entries, per item | 1651.09 | 6.20 | 266.51× | 16/16 |
| Dequeue and enqueue at depth 4 | 12.26 | 9.52 | 1.29× | 16/16 |
| Dequeue and enqueue at depth 1,024 | 283.38 | 9.71 | 29.19× | 16/16 |
| Indexed read and compare | 6.29 | 6.33 | 0.99× | 6/16 |
| Push, pop and compare | 10.60 | 9.11 | 1.16× | 16/16 |
| Copy a 2,000-element slice | 3241.00 | 3230.12 | 1.00× | 9/16 |
| 4,096 distinct integers | 160880.55 | 51198.62 | 3.14× | 16/16 |
| 4,096 integers, four distinct | 29467.18 | 3691.66 | 7.98× | 16/16 |
| Split the README into lines | 8108.92 | 5758.88 | 1.41× | 16/16 |
| Distinct README lines | 7057.92 | 3558.54 | 1.98× | 16/16 |
| README queue, normalize and deduplicate | 25516.25 | 17531.67 | 1.46× | 16/16 |
| 16 distinct IDs | 483.82 | 481.80 | 1.00× | 9/16 |
| 4,096 copies of one ID | 12573.13 | 10355.01 | 1.21× | 16/16 |
| 4,096 IDs, four distinct | 38008.75 | 33882.29 | 1.12× | 16/16 |
| 4,096 IDs, eight distinct | 69195.15 | 45099.32 | 1.53× | 16/16 |
| 4,096 IDs, 128 distinct | 681041.62 | 50885.38 | 13.38× | 16/16 |
| 1,024 distinct IDs | 1386989.50 | 16239.50 | 85.41× | 16/16 |
| 4,096 distinct IDs | 16237541.50 | 62062.50 | 261.63× | 16/16 |
| 8,192 distinct IDs | 69363458.50 | 238500.00 | 290.83× | 16/16 |

The indexed read took 0.04 ns longer at the median. Slicing and the 16-ID case changed by less than 1%. The large drain and distinct-ID ratios describe specific workloads with quadratic baselines. They do not estimate a whole application's speedup.

## Reproduction

Use separate target directories for the baseline and current CLI builds. From the current checkout, run the [paired benchmark](../../tools/benchmark/compare_collections.py) with absolute paths to the two executables.

```sh
python3 tools/benchmark/compare_collections.py "$BEFORE_KY" "$AFTER_KY" --output collections.json
cargo test --locked -p kyna-runtime --test queue_and_unique
cargo test --locked -p ky --test text_operations
```

[Raw samples and hashes](collections-m4.json) include batch sizes, reference results, the input digest and both CLI digests. The runtime tests compare wrapped arrays to a vector reference and cover collection of cycles, release of removed entries, Unicode, mixed numbers and object identity. The CLI tests run identical programs through native execution and the REPL.
