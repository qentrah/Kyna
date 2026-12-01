use robust::{orient2d, Coord};
pub type Point = [f64; 2];
pub fn orientation(a: Point, b: Point, c: Point) -> i64 {
    let p = |[x, y]: Point| Coord { x, y };
    let det = orient2d(p(a), p(b), p(c));
    if det > 0.0 {
        1
    } else if det < 0.0 {
        -1
    } else {
        0
    }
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
        orientation(c, d, a),
        orientation(c, d, b),
    );
    let mut ends = Vec::new();
    for (sign, p, s, t) in [(ac, c, a, b), (ad, d, a, b), (ca, a, c, d), (cb, b, c, d)] {
        if sign == 0 && within(p, s, t) && !ends.contains(&p) {
            ends.push(p);
        }
    }
    if !ends.is_empty() {
        return ends;
    }
    if ac * ad >= 0 || ca * cb >= 0 {
        return vec![];
    }
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    let (u, v) = (d[0] - c[0], d[1] - c[1]);
    let t = ((c[0] - a[0]) * v - (c[1] - a[1]) * u) / (x * v - y * u);
    vec![[a[0] + t * x, a[1] + t * y]]
}
