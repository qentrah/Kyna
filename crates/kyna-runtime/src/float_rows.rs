// The emitter checks all four spans before entry. Each row accumulates
// left to right, including zero inputs, signed zeros and nonfinite values.
#[inline]
pub fn local_float_rows<const WIDTH: usize, const RELU: bool>(
    matrix: &[Float],
    input: &[Float],
    bias: &[Float],
    output: &mut [Float],
) {
    let rows = matrix.as_chunks::<WIDTH>().0;
    let finish = |x: Float| if RELU && x.0 < 0.0 { Float(0.0) } else { x };
    const LANES: usize = 8;
    let (blocks, tail) = rows.as_chunks::<LANES>();
    let mut at = 0;
    for block in blocks {
        let mut sums = [Float(0.0); LANES];
        sums.copy_from_slice(&bias[at..at + LANES]);
        for (i, &x) in input.iter().enumerate() {
            for lane in 0..LANES {
                sums[lane] = float_add(sums[lane], float_mul(block[lane][i], x));
            }
        }
        for lane in 0..LANES {
            output[at + lane] = finish(sums[lane]);
        }
        at += LANES;
    }
    for row in tail {
        let mut sum = bias[at];
        for (&w, &x) in row.iter().zip(input) {
            sum = float_add(sum, float_mul(w, x));
        }
        output[at] = finish(sum);
        at += 1;
    }
}
