fn is_prime(n: i32) -> bool {
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    n >= 2
}
fn main() {
    let count = (2..=50_000).filter(|&n| is_prime(n)).count();
    println!("{count}");
}
