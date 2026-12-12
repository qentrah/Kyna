# Independent float rows on Apple M4

The native compiler can now evaluate eight independent matrix rows together. It still accumulates each dot product in source order. The [paired samples](neural-rows-m4.json) compare release CLIs built with rustc 1.98.1 on macOS arm64. The baseline is Kyna `209f157`. Kyna Labs revision `cbb6d3e` contains the five added model variants, runner and NumPy checks. The original digit experiment is a separate optional input.

## Compiler behavior

Previously, each loop over rows issued an independent checked dot product. The new pass recognizes a row-local accumulator initialized from a bias array, a contiguous row of weights, a shared input vector and one output per row. It also permits an exact negative-to-positive-zero clamp and clearing an independent scratch slot. The inner width must be a literal from 1 through 4,096. Unknown layouts, mutable dependencies, aliased outputs and extra effects stay on the existing path.

The emitter validates every slice before writing. In particular, a scratch buffer shorter than the output requires the original loop so a caught error can observe the write just before the failure. The original loop handles tracing and failed guards. The Rust runtime processes groups of eight, followed by individual rows. It neither discards zero inputs nor changes summation order. Tests cover odd dimensions, cancellation, infinities, NaN, signed zero, invalid ranges and source locations.

[Goto and van de Geijn](https://doi.org/10.1145/1356052.1356053) discuss reusing inputs across a small block of outputs. [Georganas et al.](https://arxiv.org/abs/1906.06440) use a shared matrix primitive across multiple neural architectures. Here the shared operation is a matrix-vector product. Trials with four, eight and sixteen rows favored eight as a compromise. Sixteen left a long scalar tail on layers with 24 outputs. No model names, digit data or external math libraries are embedded in the compiler.

## Runtime

Median milliseconds over 16 alternating before/after pairs per model after warmup. The timer covers the Kyna computation and loss, excluding startup, data loading and serialization. All 16 pairs improved for every phase. Compare within a row because schedules differ. The five added models train for eight epochs on 1,408 images and evaluate 389 images 48 times. The original model trains for 30 epochs, fine-tunes for 12 and evaluates shifted digits 96 times.

| Model | Training before | Training after | Inference before | Inference after |
|---|---:|---:|---:|---:|
| Autoencoder | 11.653 | 10.596 | 7.891 | 6.242 |
| Pooled convolution | 7.384 | 6.152 | 11.600 | 9.477 |
| All convolution windows | 12.537 | 9.524 | 17.764 | 12.846 |
| Last recurrent state | 12.517 | 9.697 | 20.060 | 15.408 |
| All recurrent states | 21.317 | 15.094 | 31.441 | 21.331 |
| Original digit classifier | 37.575 | 30.960 | 17.370 | 11.923 |

The original model's fine-tuning fell from 15.019 to 12.406 ms. All 2,410 final parameters matched its stored checkpoint. For the other models the harness compared every held-out output, loss and final parameter with NumPy and required identical serialized results across both binaries.

## Model tradeoffs

The autoencoder trains both layers. The convolutional and recurrent classifiers train a linear output over fixed features. Following the [joined recurrent state approach](https://www.ai.rug.nl/minds/uploads/2261_LukoseviciusJaeger09.pdf#page=24), the larger variants retain intermediate features. At initialization seed 910 this raised correct classifications from 150 to 353 for convolution and from 156 to 354 for recurrence, out of 389. The improvement held across four initializations. The larger readouts add parameters and cost more per prediction. These are development comparisons on one reused split. The accuracy gains come from model design, independent of compiler speed.

## Build costs

The [follow-up measurements](neural-training-m4.md) cover the subsequent compiler change and full CNN and RNN training. The numbers below describe the original row implementation.

The runtime gains have a compilation cost. With dependencies warm, rebuilding the five-model application rose from 1,500 to 1,631 ms (+8.7%) and the original classifier from 971 to 1,008 ms (+3.8%). Immediate repeats rose from 92.0 to 92.7 ms and 94.9 to 96.0 ms, respectively. The five-model executable grew by 16,512 bytes. The original classifier grew by 32 bytes.

For each application, run the baseline twice, then the candidate twice, in the same native Cargo cache. Switching compilers changes the generated application. The second call reuses its exact build. Discard one complete warmup cycle and take the median of six more per category. The build timings include process launch. Each executable matched the SHA-256 of its timed counterpart. The fixed ordering and single M4 limit generalization.
