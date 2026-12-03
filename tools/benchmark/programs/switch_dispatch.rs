fn main() {
    let mut total = 0;
    for i in 0..10_000 {
        total += match i % 4 {
            0 => 1,
            1 => 2,
            2 => 3,
            _ => 4,
        };
    }
    println!("{total}");
}
