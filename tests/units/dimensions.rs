mod unit;
use unit::dimensions;
#[test]
fn platform_limits() {
    let max = i64::from(i32::MAX);
    assert_eq!(dimensions(1, max), Ok([1., max as f32]));
    assert_eq!(dimensions(640, 480), Ok([640., 480.]));
}
#[test]
fn either_axis_can_fail() {
    for n in [i64::MIN, -1, 0, i32::MAX as i64 + 1, i64::MAX] {
        for r in [dimensions(1, n), dimensions(n, 1)] {
            assert_eq!(
                r.unwrap_err(),
                "window dimensions must be positive 32-bit integers"
            );
        }
    }
}
#[cfg(not(test))]
fn main() {
    measure("window size", 500000, 640, || {
        dimensions(std::hint::black_box(640), 480).unwrap()[0] as usize
    });
}
#[cfg(not(test))]
include!("measure.rs");
