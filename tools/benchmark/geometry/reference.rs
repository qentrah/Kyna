use std::hint::black_box;
use std::time::Instant;

fn main() {
    let arg = std::env::args().nth(1).unwrap();
    let start = Instant::now();
    if arg == "session" {
        for _ in 0..100 {
            let mut session = kyna_sdk::Session::default();
            session
                .submit("if (geometryOrientation([0,0],[1,0],[2,1]) != 1) { throw 1; }")
                .unwrap();
        }
        println!("100\n{}", start.elapsed().as_nanos());
        return;
    }
    let count: i64 = arg.parse().unwrap();
    let start = Instant::now();
    let mut sum = 0;
    for i in 0..count {
        sum += kyna_science::orientation(
            black_box([0., 0.]),
            black_box([1., 0.]),
            black_box([2., (i % 5 - 1) as f64]),
        );
    }
    let elapsed = start.elapsed().as_nanos();
    println!("{sum}\n{elapsed}");
}
