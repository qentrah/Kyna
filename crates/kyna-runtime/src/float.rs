/// A Kyna floating-point value whose display uses six significant digits.
#[derive(Copy, Clone, PartialEq, PartialOrd)]
pub struct Float(pub f64);

// Compare before any potentially lossy integer-to-float conversion.
// The upper limit is exclusive because i64::MAX rounds up to 2^63 as f64.
impl PartialOrd<Float> for i64 {
    fn partial_cmp(&self, other: &Float) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering;
        let real = other.0;
        let limit = 2f64.powi(63);
        if real.is_nan() {
            return None;
        }
        if real >= limit {
            return Some(Ordering::Less);
        }
        if real < -limit {
            return Some(Ordering::Greater);
        }
        let truncated = real as i64;
        match self.cmp(&truncated) {
            Ordering::Equal => (truncated as f64).partial_cmp(&real),
            order => Some(order),
        }
    }
}

impl PartialEq<Float> for i64 {
    fn eq(&self, other: &Float) -> bool {
        self.partial_cmp(other) == Some(std::cmp::Ordering::Equal)
    }
}

impl PartialOrd<i64> for Float {
    fn partial_cmp(&self, other: &i64) -> Option<std::cmp::Ordering> {
        other.partial_cmp(self).map(std::cmp::Ordering::reverse)
    }
}

impl PartialEq<i64> for Float {
    fn eq(&self, other: &i64) -> bool {
        other.eq(self)
    }
}

impl std::fmt::Display for Float {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value = self.0;
        if value.is_sign_negative() {
            f.write_str("-")?;
        }
        if value.is_nan() {
            return f.write_str("nan");
        }
        if value.is_infinite() {
            return f.write_str("inf");
        }

        // Select the notation from the rounded exponent, including carry into
        // the next decade. This matches the reference runtime's defaultfloat.
        let scientific = format!("{:.5e}", value.abs());
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        let exponent: i32 = exponent.parse().unwrap();
        if !(-4..6).contains(&exponent) {
            let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
            return write!(f, "{mantissa}e{exponent:+03}");
        }
        let decimals = (5 - exponent) as usize;
        let decimal = format!("{:.*}", decimals, value.abs());
        if decimals == 0 {
            return f.write_str(&decimal);
        }
        f.write_str(decimal.trim_end_matches('0').trim_end_matches('.'))
    }
}

#[inline]
pub fn float_add(a: Float, b: Float) -> Float {
    Float(a.0 + b.0)
}
#[inline]
pub fn float_sub(a: Float, b: Float) -> Float {
    Float(a.0 - b.0)
}
#[inline]
pub fn float_mul(a: Float, b: Float) -> Float {
    Float(a.0 * b.0)
}

#[inline]
pub fn float_sqrt(value: Float) -> Float {
    Float(value.0.sqrt())
}

#[inline]
pub fn float_sin(value: Float) -> Float {
    Float(value.0.sin())
}

#[inline]
pub fn float_cos(value: Float) -> Float {
    Float(value.0.cos())
}

#[inline]
pub fn float_atan2(y: Float, x: Float) -> Float {
    Float(y.0.atan2(x.0))
}

#[inline]
pub fn float_exp(value: Float) -> Float {
    Float(value.0.exp())
}

#[inline]
pub fn float_acos(value: Float) -> Float {
    Float(value.0.acos())
}

#[inline]
pub fn float_floor(value: Float) -> Float {
    Float(value.0.floor())
}

#[inline]
pub fn float_abs(value: Float) -> Float {
    Float(value.0.abs())
}

#[inline]
pub fn float_max(a: Float, b: Float) -> Float {
    // Propagate NaNs and prefer +0 over -0 regardless of argument order.
    if a.0.is_nan() || a > b || (a == b && a.0.is_sign_positive()) {
        a
    } else {
        b
    }
}

#[inline]
pub fn float_clamp(value: Float, low: Float, high: Float) -> Float {
    if low.0.is_nan() || high.0.is_nan() || low.0 > high.0 {
        fail("KRT2205", "clamp requires ordered, non-NaN bounds");
    }
    Float(value.0.clamp(low.0, high.0))
}

#[inline]
pub fn divide(a: Float, b: Float) -> Float {
    if b.0 == 0.0 {
        fail("KRT2201", "division by zero");
    }
    Float(a.0 / b.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_comparisons_keep_full_integer_precision() {
        let exact = 9_007_199_254_740_992i64;
        assert!(exact == Float(exact as f64));
        assert!(exact + 1 > Float(exact as f64));
        assert!(Float(exact as f64) < exact + 1);
        assert!(i64::MAX < Float(2f64.powi(63)));
        assert!(i64::MIN == Float(-2f64.powi(63)));
        assert!(0 > Float(-0.5));
        assert!(0 < Float(0.5));
        assert!(0i64.partial_cmp(&Float(f64::NAN)).is_none());
    }

    #[test]
    fn matches_general_float_formatting_at_notation_boundaries() {
        for (value, expected) in [
            (1.0 / 3.0, "0.333333"),
            (0.0, "0"),
            (-0.0, "-0"),
            (999_999.0, "999999"),
            (999_999.75, "1e+06"),
            (0.0001, "0.0001"),
            (-0.00001, "-1e-05"),
            (3.125e-120, "3.125e-120"),
        ] {
            assert_eq!(Float(value).to_string(), expected);
        }
    }
}
