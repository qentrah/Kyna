use crate::orientation;
use nalgebra::Vector3;
use robust::{orient3d, Coord3D};
use std::collections::HashMap;
type V = Vector3<f64>;

pub struct Mesh {
    summary: [f64; 12],
}

fn side(a: V, b: V, c: V, p: V) -> i8 {
    let v = |p: V| Coord3D {
        x: p.x,
        y: p.y,
        z: p.z,
    };
    let d = orient3d(v(a), v(b), v(c), v(p));
    if d > 0.0 {
        1
    } else if d < 0.0 {
        -1
    } else {
        0
    }
}
fn overlaps(points: &[V], first: [usize; 3], second: [usize; 3]) -> bool {
    let a = first.map(|i| points[i]);
    let b = second.map(|i| points[i]);
    for axis in 0..3 {
        let bounds = |t: [V; 3]| {
            t.iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v[axis]), hi.max(v[axis]))
                })
        };
        let (l, r) = bounds(a);
        let (s, t) = bounds(b);
        if r < s || t < l {
            return false;
        }
    }
    let sa = a.map(|p| side(b[0], b[1], b[2], p));
    let sb = b.map(|p| side(a[0], a[1], a[2], p));
    let separated = |s: [i8; 3]| s.iter().all(|n| *n > 0) || s.iter().all(|n| *n < 0);
    if separated(sa) || separated(sb) {
        return false;
    }
    for (t, u, it, iu, s) in [(a, b, first, second, sa), (b, a, second, first, sb)] {
        let axis = (u[1] - u[0]).cross(&(u[2] - u[0])).iamax();
        let project = |p: V| [p[(axis + 1) % 3], p[(axis + 2) % 3]];
        let uv = u.map(project);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if s[i] == 0 && !iu.contains(&it[i]) {
                let p = project(t[i]);
                let edges = [
                    orientation(uv[0], uv[1], p),
                    orientation(uv[1], uv[2], p),
                    orientation(uv[2], uv[0], p),
                ];
                if edges.iter().all(|n| *n >= 0) || edges.iter().all(|n| *n <= 0) {
                    return true;
                }
            }
            if s[i] * s[j] < 0 {
                let e = [
                    side(t[i], t[j], u[0], u[1]),
                    side(t[i], t[j], u[1], u[2]),
                    side(t[i], t[j], u[2], u[0]),
                ];
                if e.iter().all(|n| *n >= 0) || e.iter().all(|n| *n <= 0) {
                    return true;
                }
            }
            if s[i] == 0 && s[j] == 0 {
                let (p, q) = (project(t[i]), project(t[j]));
                for k in 0..3 {
                    let (x, y) = (uv[k], uv[(k + 1) % 3]);
                    if orientation(p, q, x) * orientation(p, q, y) < 0
                        && orientation(x, y, p) * orientation(x, y, q) < 0
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

impl Mesh {
    pub fn load(path: &str) -> Result<Self, String> {
        let data = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::parse(&data)
    }
    fn parse(source: &str) -> Result<Self, String> {
        let mut tokens = source
            .lines()
            .flat_map(|line| line.split('#').next().unwrap().split_whitespace());
        if tokens.next() != Some("OFF") {
            return Err("expected an OFF triangle mesh".into());
        }
        fn number<T: std::str::FromStr>(t: Option<&str>) -> Result<T, String> {
            t.and_then(|s| s.parse().ok())
                .ok_or_else(|| "invalid or incomplete OFF data".into())
        }
        let n: usize = number(tokens.next())?;
        let f: usize = number(tokens.next())?;
        let _: usize = number(tokens.next())?;
        if n == 0 || f == 0 || n > source.len() / 3 || f > source.len() / 4 {
            return Err("invalid mesh dimensions".into());
        }
        let mut points = Vec::with_capacity(n);
        let mut faces = Vec::with_capacity(f);
        let mut lo = V::repeat(f64::INFINITY);
        let mut hi = V::repeat(f64::NEG_INFINITY);
        for _ in 0..n {
            let v = V::new(
                number(tokens.next())?,
                number(tokens.next())?,
                number(tokens.next())?,
            );
            if !v.iter().all(|x| x.is_finite()) {
                return Err("mesh coordinates must be finite".into());
            }
            lo = lo.inf(&v);
            hi = hi.sup(&v);
            points.push(v);
        }
        let mut edges = HashMap::new();
        let (mut area, mut volume) = (0.0, 0.0);
        for _ in 0..f {
            if tokens.next() != Some("3") {
                return Err("mesh faces must be triangles".into());
            }
            let ids: [usize; 3] = [
                number(tokens.next())?,
                number(tokens.next())?,
                number(tokens.next())?,
            ];
            if ids.iter().any(|&i| i >= n) {
                return Err("invalid vertex index".into());
            }
            let [a, b, c] = ids.map(|i| points[i]);
            let normal = (b - a).cross(&(c - a));
            if normal.norm() == 0.0 {
                return Err("degenerate triangle".into());
            }
            area += normal.norm() * 0.5;
            volume += (a - points[0]).dot(&normal) / 6.0;
            for i in 0..3 {
                let (x, y) = (ids[i], ids[(i + 1) % 3]);
                let count = edges.entry((x.min(y), x.max(y))).or_insert(0u8);
                let bit = if x < y { 1 } else { 2 };
                if *count & bit != 0 {
                    return Err("non-manifold or inconsistently oriented face".into());
                }
                *count |= bit;
            }
            faces.push(ids);
        }
        let closed = edges.values().all(|v| *v == 3);
        let min_x = |t: &[usize; 3]| t.iter().map(|&i| points[i].x).fold(f64::INFINITY, f64::min);
        faces.sort_by(|a, b| min_x(a).total_cmp(&min_x(b)));
        let intersects = faces.iter().enumerate().any(|(i, a)| {
            let max = a
                .iter()
                .map(|&i| points[i].x)
                .fold(f64::NEG_INFINITY, f64::max);
            faces[i + 1..]
                .iter()
                .take_while(|b| min_x(b) <= max)
                .any(|b| overlaps(&points, *a, *b))
        });
        Ok(Self {
            summary: [
                n as f64,
                f as f64,
                u8::from(closed) as f64,
                u8::from(intersects) as f64,
                area,
                if closed && !intersects { volume } else { 0.0 },
                lo.x,
                lo.y,
                lo.z,
                hi.x,
                hi.y,
                hi.z,
            ],
        })
    }
    pub fn inspect(&self) -> [f64; 12] {
        self.summary
    }
    pub fn volume(&self) -> Result<f64, String> {
        if self.summary[2] == 0.0 || self.summary[3] != 0.0 {
            return Err("volume requires a closed non-self-intersecting mesh".into());
        }
        Ok(self.summary[5])
    }
}

#[cfg(test)]
mod tests {
    use super::Mesh;
    #[test]
    fn distinguishes_closed_and_intersecting_surfaces() {
        let tetra =
            Mesh::parse("OFF 4 4 0 0 0 0 1 0 0 0 1 0 0 0 1 3 0 2 1 3 0 1 3 3 1 2 3 3 2 0 3")
                .unwrap();
        assert!((tetra.volume().unwrap() - 1. / 6.).abs() < 1e-12);
        let crossing = Mesh::parse(
            "OFF 6 2 0 0 0 0 1 0 0 0 1 0 0.25 0.25 -1 0.25 0.25 1 1 1 0 3 0 1 2 3 3 4 5",
        )
        .unwrap();
        assert_eq!(crossing.inspect()[3], 1.);
        assert!(crossing.volume().is_err());
    }
}
