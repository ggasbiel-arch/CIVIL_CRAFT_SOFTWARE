use crate::geometry::Point2;
use crate::sketch::distance;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub enum Constraint {
    Point(Point2),
    Line(Point2, Point2),
}
#[derive(Debug, Clone, Copy)]
pub struct Circle {
    pub center: Point2,
    pub radius: f64,
}
impl Circle {
    pub fn through(center: Point2, start: Point2) -> Result<Self, String> {
        let radius = distance(center, start);
        if !(1e-7..=1e7).contains(&radius) {
            return Err("Raio fora dos limites do modelo.".into());
        }
        Ok(Self { center, radius })
    }
    pub fn arc(
        self,
        start: Point2,
        target: Point2,
        clockwise: bool,
    ) -> Result<[Point2; 3], String> {
        if distance(self.center, target) < 1e-7 {
            return Err("Indique a direção final do arco.".into());
        }
        let angle = |p: Point2| (p[1] - self.center[1]).atan2(p[0] - self.center[0]);
        let a = angle(start);
        let sign = if clockwise { -1. } else { 1. };
        let sweep = sign * ((angle(target) - a) * sign).rem_euclid(TAU);
        if sweep.abs() * self.radius < 1e-7 {
            return Err("Indique outro ângulo final.".into());
        }
        let at = |t: f64| {
            [
                self.center[0] + self.radius * t.cos(),
                self.center[1] + self.radius * t.sin(),
            ]
        };
        Ok([start, at(a + sweep / 2.), at(a + sweep)])
    }
    pub fn outline(self) -> Vec<Point2> {
        (0..=72)
            .map(|i| {
                let a = i as f64 * TAU / 72.;
                [
                    self.center[0] + self.radius * a.cos(),
                    self.center[1] + self.radius * a.sin(),
                ]
            })
            .collect()
    }
}
type Vec3 = [f64; 3];
fn dot(a: Vec3, b: Vec3) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
/// Intersect signed line-distance planes in (x,y,r). Point constraints
/// reduce to a pair of planes and a cone after translating one point to zero.
pub fn tangent_circles(references: [Constraint; 3]) -> Vec<Circle> {
    let anchor = references.iter().find_map(|c| {
        if let Constraint::Point(p) = c {
            Some(*p)
        } else {
            None
        }
    });
    let origin = anchor.unwrap_or_else(|| match references[0] {
        Constraint::Line(a, _) | Constraint::Point(a) => a,
    });
    let rel = |p: Point2| [p[0] - origin[0], p[1] - origin[1]];
    let mut solutions = vec![];
    for mask in 0..(1
        << references
            .iter()
            .filter(|r| matches!(r, Constraint::Line(..)))
            .count())
    {
        let mut eq = vec![];
        let mut skipped = false;
        let mut line = 0;
        for c in references {
            match c {
                Constraint::Point(p) => {
                    if !skipped && Some(p) == anchor {
                        skipped = true;
                        continue;
                    }
                    let [x, y] = rel(p);
                    eq.push(([2. * x, 2. * y, 0.], x * x + y * y));
                }
                Constraint::Line(a, b) => {
                    let l = distance(a, b);
                    if l < 1e-8 {
                        return vec![];
                    }
                    let nx = (b[1] - a[1]) / l;
                    let ny = (a[0] - b[0]) / l;
                    let sign = if mask & (1 << line) == 0 { 1. } else { -1. };
                    line += 1;
                    let [x, y] = rel(a);
                    eq.push(([nx, ny, sign], nx * x + ny * y));
                }
            }
        }
        let (a, da) = eq[0];
        let (b, db) = eq[1];
        let n = cross(a, b);
        let norm = dot(n, n);
        if norm < 1e-20 {
            continue;
        }
        let (u, v) = (cross(b, n), cross(n, a));
        let q: Vec3 = std::array::from_fn(|i| (da * u[i] + db * v[i]) / norm);
        let dir = n.map(|v| v / norm.sqrt());
        let mut roots = vec![];
        if let Some(&(c, dc)) = eq.get(2) {
            let det = dot(c, dir);
            if det.abs() > 1e-12 {
                roots.push((dc - dot(c, q)) / det);
            }
        } else {
            let cone = |a: Vec3, b: Vec3| a[0] * b[0] + a[1] * b[1] - a[2] * b[2];
            let (aa, bb, cc) = (cone(dir, dir), 2. * cone(q, dir), cone(q, q));
            if aa.abs() < 1e-12 {
                if bb.abs() > 1e-12 {
                    roots.push(-cc / bb);
                }
            } else {
                let disc = bb * bb - 4. * aa * cc;
                if disc >= -1e-10 * (1. + bb * bb + (4. * aa * cc).abs()) {
                    let s = disc.max(0.).sqrt();
                    roots.extend([(-bb - s) / (2. * aa), (-bb + s) / (2. * aa)]);
                }
            }
        }
        for t in roots {
            let radius = q[2] + t * dir[2];
            let center = [origin[0] + q[0] + t * dir[0], origin[1] + q[1] + t * dir[1]];
            if (1e-7..=1e7).contains(&radius)
                && center.iter().all(|v| v.abs() <= 1e7)
                && !solutions.iter().any(|s: &Circle| {
                    distance(s.center, center) < 1e-7 && (s.radius - radius).abs() < 1e-7
                })
            {
                solutions.push(Circle { center, radius });
            }
        }
    }
    solutions
}
