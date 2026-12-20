# Rebuilding and training neural networks on Apple M4

This follow-up to the [float row measurements](neural-rows-m4.md) uses the same machine and toolchain. [Raw samples and executable hashes](neural-training-m4.json) cover Kyna `209f157` (before row interleaving), `8bfb7e8` (previous) and the compiler change in this revision (fixed). The neural workload and checks live in Kyna Labs revision `fb2b01d`.

## Native compilation

For applications using services without GUI or science, Kyna now runs `cargo rustc` with `-C opt-level=2` on the generated application. Cargo still builds dependencies with the normal release profile. This preserves local ThinLTO, which mattered for training speed in preliminary trials. The compiler keeps the same guard conditions, error paths and arithmetic order.

The table shows median milliseconds from CLI launch through publication with dependencies warm. All three compilers built each individual source. The first row uses the original frozen-feature program from Kyna Labs `cbb6d3e`. The third adds the full backward passes. The final row exercises the repository's file-backed JSON task list.

| Application | Before rows | Previous | Fixed | Change from previous | Fixed repeat |
|---|---:|---:|---:|---:|---:|
| Original five models | 1498.8 | 1627.8 | 1382.1 | -15.1% | 94.2 |
| Original digit classifier | 944.9 | 973.9 | 949.9 | -2.5% | 93.5 |
| Five models with full training | 2037.2 | 2171.1 | 1861.9 | -14.2% | 94.1 |
| JSON task list | 694.7 | 702.3 | 687.3 | -2.1% | 90.4 |

The digit classifier regained most of the previous increase in build time. Its median was still 5 ms (0.5%) above the pre-interleaving baseline. The JSON task list produced the expected forty records on all three compilers.

The runner rotates compiler order each round and discards one warmup round. Before each rebuild it updates the timestamp of the generated entry point. Each rebuild must change the linked executable's modification time and its immediate repeat must preserve it. The runner verifies the staged executable's SHA-256 against Cargo's output and all trials of that compiler and source. Each workload has six measured rounds. The smaller digit classifier has a further twelve rounds after a separate warmup, pooled with the first six. The results describe one machine with cached dependencies. Small differences can reflect scheduling noise.

## Runtime checks

Both comparisons run the full training program with identical data on each side. The following medians in milliseconds use 12 alternating pairs against the previous compiler. The raw file also includes a separate 16-pair comparison against the pre-interleaving baseline. Each binary receives a warmup. Timing excludes process launch, loading, compilation and output serialization.

| Model | Train previous | Train fixed | Infer previous | Infer fixed |
|---|---:|---:|---:|---:|
| Autoencoder | 10.516 | 10.641 | 6.209 | 6.207 |
| Pooled CNN | 18.769 | 18.814 | 9.571 | 9.561 |
| Last-state RNN | 34.535 | 32.164 | 15.423 | 15.388 |
| All-window CNN | 23.543 | 23.533 | 12.856 | 12.872 |
| All-state RNN | 41.650 | 39.533 | 21.362 | 21.308 |
| Original digit classifier | 30.921 | 27.224 | 11.874 | 11.933 |

The five models train on 1,408 images for eight epochs and evaluate 389 images 48 times. The separate original classifier follows its 30/12/96 schedule and matches its stored checkpoint. Serialized model results agree exactly across compilers. Python supplies the local dataset and a NumPy reference for every output, loss and parameter. Kyna performs the timed computation, including the backward passes.

## Training methods

The CNN accumulates filter gradients across all six windows. The RNN uses [backpropagation through time](https://doi.org/10.1109/5.58337) across all eight rows. Both update their shared weights once per image. At seed 910 the pooled CNN improved from 150 to 231 correct predictions, the all-window CNN from 353 to 376, the last-state RNN from 156 to 253 and the all-state RNN from 354 to 367. Each score uses the same 389 development images as the earlier frozen-feature experiment. Training both layers requires more computation per image. The accuracy changes come from training, independently of the compiler choice.
