fn is_prime(n: i64) -> bool {
    let mut d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn main() {
    let limit: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!(limit <= i64::from(i32::MAX));
    let mut count = 0;
    for n in 2..=limit {
        if is_prime(n) {
            count += 1;
        }
    }
    println!("{count}");
}
