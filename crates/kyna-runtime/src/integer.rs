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

pub fn add(a: i64, b: i64) -> i64 {
    a.checked_add(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'add'"))
}

pub fn subtract(a: i64, b: i64) -> i64 {
    a.checked_sub(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'subtract'"))
}

pub fn multiply(a: i64, b: i64) -> i64 {
    a.checked_mul(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'multiply'"))
}

pub fn check_call_depth(depth: usize) {
    if depth >= 4096 {
        fail("KVM2004", "maximum call depth of 4096 exceeded");
    }
}

pub fn remainder(a: i64, b: i64) -> i64 {
    if b == 0 {
        fail("KRT2201", "remainder by zero");
    }
    a.wrapping_rem(b)
}
