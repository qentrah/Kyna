fn twice(n: i64) -> i64 {
    n * 2
}
fn main() {
    let callback: fn(i64) -> i64 = twice;
    let total: i64 = (0..10_000).map(callback).sum();
    println!("{total}");
}
