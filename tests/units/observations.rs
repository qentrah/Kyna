mod unit;
use unit::count;
#[test]
fn columns_are_features() {
    assert_eq!(count(&[vec![1., 2., 3.], vec![4., 5., 6.]]), Ok(3));
    assert!(count(&[]).is_err());
    assert!(count(&[vec![]]).is_err());
    assert!(count(&[vec![1.], vec![1., 2.]]).is_err());
}
#[test]
fn invalid_features_are_rejected_before_allocation() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(count(&[vec![1.], vec![value]]).is_err());
    }
    let mut features = vec![vec![]; 10001];
    features[0] = vec![0.; 1000];
    assert_eq!(
        count(&features).unwrap_err(),
        "feature matrix exceeds ten million values"
    );
}
#[cfg(not(test))]
fn main() {
    let features = vec![vec![1.; 256]; 16];
    measure("4096 feature values", 5000, 256, || {
        count(std::hint::black_box(&features)).unwrap()
    });
}
#[cfg(not(test))]
include!("measure.rs");
