use kyna_runtime::{local_float_rows, Float};

fn check<const WIDTH: usize, const RELU: bool>(n: usize) {
    let weights: Vec<_> = (0..n * WIDTH)
        .map(|i| Float(((i * 17) % 53) as f64 / 11.0 - 3.0))
        .collect();
    let input: Vec<_> = (0..WIDTH).map(|i| Float(i as f64 / 7.0 - 0.5)).collect();
    let bias: Vec<_> = (0..n).map(|j| Float(j as f64 / 13.0 - 1.0)).collect();
    let mut output = vec![Float(42.0); n];
    local_float_rows::<WIDTH, RELU>(&weights, &input, &bias, &mut output);
    for j in 0..n {
        let mut sum = bias[j].0;
        for i in 0..WIDTH {
            sum += weights[j * WIDTH + i].0 * input[i].0;
        }
        if RELU && sum < 0.0 {
            sum = 0.0;
        }
        assert_eq!(output[j].0.to_bits(), sum.to_bits());
    }
}

#[test]
fn each_output_preserves_row_order_for_blocks_and_tails() {
    for n in 0..=35 {
        check::<1, false>(n);
        check::<3, true>(n);
        check::<17, false>(n);
        check::<24, true>(n);
        check::<64, false>(n);
    }
}

#[test]
fn relu_preserves_negative_zero_nan_and_cancellation() {
    let mut matrix = [Float(-0.0); 9 * 3];
    for row in matrix.as_chunks_mut::<3>().0.iter_mut().skip(2) {
        row.copy_from_slice(&[Float(1e16), Float(-1e16), Float(3.0)]);
    }
    matrix[3] = Float(f64::INFINITY);
    let mut result = [Float(0.0); 9];
    let mut bias = [Float(1.0); 9];
    bias[0] = Float(-0.0);
    local_float_rows::<3, true>(&matrix, &[Float(1.0); 3], &bias, &mut result);
    assert_eq!(result[0].0.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(result[1].0, f64::INFINITY);
    assert!(result[2..].iter().all(|v| v.0 == 3.0));
    local_float_rows::<3, true>(&matrix, &[Float(0.0); 3], &bias, &mut result);
    assert!(result[1].0.is_nan());
}
