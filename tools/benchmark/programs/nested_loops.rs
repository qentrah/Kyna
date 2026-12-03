fn main() {
    let mut total = 0;
    for i in 0..200 {
        for j in 0..200 {
            total += i * j;
        }
    }
    println!("{total}");
}
