use std::{env, fs, hint::black_box, time::Instant};
fn main() {
    let data = fs::read_to_string(env::args().nth(1).unwrap()).unwrap();
    let n: usize = env::args().nth(2).unwrap().parse().unwrap();
    kyna_compiler::check(&data).unwrap();
    let start = Instant::now();
    for _ in 0..n {
        kyna_compiler::check(black_box(&data)).unwrap();
    }
    println!("{}", start.elapsed().as_nanos() / n as u128);
}
