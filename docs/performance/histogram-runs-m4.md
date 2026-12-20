# Counting sort on Apple M4

This follow-up used the [same algorithm study](front-end-and-insertion-m4.md) with the merged compiler at `7e7af97` as its baseline. [Raw measurements](histogram-runs-m4.json) include both release CLI hashes, generated binary hashes, the Kyna source hash and the expected checksums.

Kyna counts occurrences into 4,096 bins and writes the sorted values back to a private integer array. The native Rust runtime now combines equal keys in a checked addition. Three identical leading keys select a scan of consecutive runs. Other inputs use groups of four and a scalar tail. The prefix is a performance hint only. Every group is checked independently, and any overflowing group runs one increment at a time to preserve the last successful count.

For output runs of four through fifteen elements, two fixed-size writes can overlap because they store the same value. Both stay within the validated slice. Shorter runs have direct writes. Longer runs use slice fill. The existing compiler guards still send invalid output spans and traced execution through the original Kyna loop.

## Results

Median microseconds for 32,768 integers. The Kyna timer covers counting and writing. Input generation, checksum verification, startup and compilation are excluded.

| Input | Before | After | Time saved |
|---|---:|---:|---:|
| Random | 49.376 | 26.771 | 45.8% |
| Ordered | 61.625 | 16.230 | 73.7% |
| Reversed | 62.041 | 16.312 | 73.7% |
| Four distinct keys | 36.584 | 33.812 | 7.6% |

Python alternated the two programs over 20 trials after one warmup each, checking every result against a separately sorted list. Each of the four distributions ran at 4,096, 8,192, 12,288, 16,384, 32,768, 65,536 and 131,072 elements. All 28 medians improved, by 6.2% to 78.6%. These results describe this machine and distribution set. A repeated prefix followed by scattered values can select a less efficient scan.

The size sweep exposed two regressions during development. Fixed-width writes alone added overhead to one-element runs. Combining only aligned groups of four missed runs of three. Direct short writes and the consecutive scan addressed both. Another 160 executions covered small arrays and boundaries with both compilers. Runtime tests check untouched neighbors and partial groups. CLI tests catch overflowing additions on both histogram paths and verify the stored counts.
