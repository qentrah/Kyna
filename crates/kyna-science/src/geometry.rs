use robust::{orient2d, Coord};
pub type Point = [f64; 2];
pub fn orientation(a: Point, b: Point, c: Point) -> i64 {
    let det = signed_area2(a, b, c);
    if det > 0.0 {
        1
    } else if det < 0.0 {
        -1
    } else {
        0
    }
}
fn signed_area2(a: Point, b: Point, c: Point) -> f64 {
    let p = |[x, y]: Point| Coord { x, y };
    orient2d(p(a), p(b), p(c))
}
pub fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

pub fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.partial_cmp(b).expect("coordinates must be finite"));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    fn half<'a>(points: impl Iterator<Item = &'a Point>) -> Vec<Point> {
        let mut out = Vec::new();
        for &p in points {
            while out.len() >= 2 && orientation(out[out.len() - 2], out[out.len() - 1], p) <= 0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    }
    let mut out = half(points.iter());
    out.extend(half(points.iter().rev()));
    out
}

pub fn intersection(a: Point, b: Point, c: Point, d: Point) -> Vec<Point> {
    let within = |p: Point, s: Point, t: Point| {
        (0..2).all(|i| s[i].min(t[i]) <= p[i] && p[i] <= s[i].max(t[i]))
    };
    let (ac, ad, ca, cb) = (
        orientation(a, b, c),
        orientation(a, b, d),
        signed_area2(c, d, a),
        signed_area2(c, d, b),
    );
    let mut ends = Vec::new();
    for (sign, p, s, t) in [
        (ac as f64, c, a, b),
        (ad as f64, d, a, b),
        (ca, a, c, d),
        (cb, b, c, d),
    ] {
        if sign == 0.0 && within(p, s, t) && !ends.contains(&p) {
            ends.push(p);
        }
    }
    if !ends.is_empty() {
        return ends;
    }
    if ac * ad >= 0 || ca == 0.0 || cb == 0.0 || ca.is_sign_positive() == cb.is_sign_positive() {
        return vec![];
    }
    // Opposite signed distances to CD give the fraction along AB. Reusing
    // the adaptive determinants avoids cancellation for near-parallel lines.
    let (left, right) = (ca.abs(), cb.abs());
    let scale = left.max(right);
    let t = (left / scale) / ((left / scale) + (right / scale));
    vec![std::array::from_fn(|i| (1.0 - t) * a[i] + t * b[i])]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn near_parallel_crossing_has_finite_midpoint() {
        let a = [0., 0.];
        let b = [134217728., 134217727.];
        let c = [-0.5, -0.5];
        let d = [134217728.5, 134217727.5];
        for (p, q, r, s) in [(a, b, c, d), (b, a, c, d), (c, d, a, b), (d, c, b, a)] {
            assert_eq!(intersection(p, q, r, s), [[67108864., 67108863.5]]);
        }
        assert!(intersection(a, b, [0., 1.], [134217728., 134217728.]).is_empty());
        assert_eq!(intersection(a, b, a, b), [a, b]);
    }
}
