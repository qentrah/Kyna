use kyna_science::{intersection, orientation};
use std::{hint::black_box, time::Instant};

fn main() {
    let cross = intersection(
        [0., 0.],
        [134217728., 134217727.],
        [-0.5, -0.5],
        [134217728.5, 134217727.5],
    );
    println!("{}", cross == [[67108864., 67108863.5]]);
    let a = [0., 0.];
    let b = [1., 1.];
    let mut c = [1., 0.];
    for _ in 0..9 {
        let mut total = 0;
        let start = Instant::now();
        for i in 0..500000 {
            c[1] = (i % 4) as f64;
            total += orientation(black_box(a), black_box(b), black_box(c));
        }
        let elapsed = start.elapsed().as_nanos();
        println!("{total} {elapsed}");
    }
}
