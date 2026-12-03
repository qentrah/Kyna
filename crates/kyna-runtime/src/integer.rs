pub fn argument_int(index: i64) -> i64 {
    let position = usize::try_from(index)
        .unwrap_or_else(|_| fail("KRTARGS", "argument index must be nonnegative"));
    let argument = std::env::args_os()
        .skip(1)
        .nth(position)
        .unwrap_or_else(|| {
            fail(
                "KRTARGS",
                &format!("missing integer argument at index {index}"),
            )
        });
    argument
        .to_str()
        .and_then(|text| text.parse().ok())
        .unwrap_or_else(|| {
            fail(
                "KRTARGS",
                &format!("argument at index {index} must be a signed 64-bit integer"),
            )
        })
}

#[inline]
pub fn add(a: i64, b: i64) -> i64 {
    a.checked_add(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'add'"))
}

#[inline]
pub fn subtract(a: i64, b: i64) -> i64 {
    a.checked_sub(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'subtract'"))
}

#[inline]
pub fn square(value: i64) -> i64 {
    // floor(sqrt(i64::MAX)). Check the operand once to avoid computing
    // the high half of a wide product on every iteration.
    const MAX_ROOT: i64 = 3_037_000_499;
    if !(-MAX_ROOT..=MAX_ROOT).contains(&value) {
        fail("KRT2204", "integer overflow while evaluating 'multiply'");
    }
    value.wrapping_mul(value)
}

#[inline]
pub fn consecutive_product(value: i64, successor: i64) -> i64 {
    if value.wrapping_add(1) != successor {
        return multiply(value, successor);
    }
    // The caller evaluates checked value + 1 first. The extrema here are
    // the bounds for value * (value + 1) <= i64::MAX.
    if !(-3_037_000_500..=3_037_000_499).contains(&value) {
        fail("KRT2204", "integer overflow while evaluating 'multiply'");
    }
    value.wrapping_mul(successor)
}

#[inline]
pub fn multiply(a: i64, b: i64) -> i64 {
    a.checked_mul(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'multiply'"))
}

#[inline]
pub fn check_call_depth(depth: usize) {
    if depth >= 4096 {
        fail("KVM2004", "maximum call depth of 4096 exceeded");
    }
}

#[inline]
pub fn remainder(a: i64, b: i64) -> i64 {
    if b == 0 {
        fail("KRT2201", "remainder by zero");
    }
    a.wrapping_rem(b)
}
