#[inline]
pub fn int_abs(value: i64) -> i64 {
    value.checked_abs().unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'math.abs'"))
}

#[inline]
pub fn int_max(a: i64, b: i64) -> i64 {
    a.max(b)
}

#[inline]
pub fn int_clamp(value: i64, low: i64, high: i64) -> i64 {
    if low > high {
        fail("KRT2205", "clamp requires ordered, non-NaN bounds");
    }
    value.clamp(low, high)
}
pub fn checked_width(value: Value, bits: u8, signed: bool) -> i64 {
    let n=coerce::<i64>(value);
    let limit=1i64 << (bits - u8::from(signed));
    if n < (if signed {-limit} else {0}) || n >= limit {
        fail("KRT2204", &format!("integer overflow for {}{bits}",if signed {"i"}else{"u"}));
    }
    n
}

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

// Only a failing integer operation needs to install its source location.
// Keep the guard alive across fail() so a caught error restores the caller's site.
macro_rules! checked_integer {
    ($name:ident, $located:ident, ($($arg:ident),+), $result:expr, $code:literal, $message:literal) => {
        #[inline]
        pub fn $name($($arg: i64),+) -> i64 {
            $located($($arg,)+ || ())
        }

        #[inline]
        pub fn $located<G>($($arg: i64,)+ locate: impl FnOnce() -> G) -> i64 {
            $result.unwrap_or_else(|| {
                let _guard = locate();
                fail($code, $message)
            })
        }
    };
}

checked_integer!(
    add,
    add_at,
    (a, b),
    a.checked_add(b),
    "KRT2204",
    "integer overflow while evaluating 'add'"
);
checked_integer!(
    subtract,
    subtract_at,
    (a, b),
    a.checked_sub(b),
    "KRT2204",
    "integer overflow while evaluating 'subtract'"
);
checked_integer!(
    multiply,
    multiply_at,
    (a, b),
    a.checked_mul(b),
    "KRT2204",
    "integer overflow while evaluating 'multiply'"
);
checked_integer!(
    remainder,
    remainder_at,
    (a, b),
    (b != 0).then(|| a.wrapping_rem(b)),
    "KRT2201",
    "remainder by zero"
);

// Signed integer quotient, truncated toward zero. Keep division by zero
// distinct from the only signed division overflow (i64::MIN / -1).
#[inline]
pub fn int_div(a: i64, b: i64) -> i64 {
    if b == 0 {
        fail("KRT2201", "integer division by zero");
    }
    a.checked_div(b)
        .unwrap_or_else(|| fail("KRT2204", "integer overflow while evaluating 'intDiv'"))
}

// Check the root once to avoid the high half of a wide product.
checked_integer!(
    square,
    square_at,
    (x),
    (-3_037_000_499..=3_037_000_499)
        .contains(&x)
        .then(|| x.wrapping_mul(x)),
    "KRT2204",
    "integer overflow while evaluating 'multiply'"
);

checked_integer!(
    consecutive_product,
    consecutive_product_at,
    (x, successor),
    if x.wrapping_add(1) == successor {
        (-3_037_000_500..=3_037_000_499)
            .contains(&x)
            .then(|| x.wrapping_mul(successor))
    } else {
        x.checked_mul(successor)
    },
    "KRT2204",
    "integer overflow while evaluating 'multiply'"
);

#[inline]
pub fn check_call_depth(depth: usize) {
    if depth >= 4096 {
        fail("KVM2004", "maximum call depth of 4096 exceeded");
    }
}
