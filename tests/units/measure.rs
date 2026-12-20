fn measure(name: &str, iterations: usize, expected: usize, mut operation: impl FnMut() -> usize) {
    let start = std::time::Instant::now();
    let mut sum = 0;
    for _ in 0..iterations {
        sum += std::hint::black_box(operation());
    }
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(sum, expected * iterations);
    println!("{name}\t{iterations}\t{elapsed}");
}
