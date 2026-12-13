use std::hint::black_box;

fn main() {
    let valid = "fn double(n: int): int { return n * 2; } print(double(21));";
    let invalid = "fn f(n: int): int { return n; } f(false);";
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    for _ in 0..count {
        kyna_sdk::check(black_box(valid)).unwrap();
        let error = kyna_sdk::check_detailed(black_box(invalid)).unwrap_err();
        assert_eq!(error.code, "KSEM1202");
    }
    println!("{}", count * 2);
}
