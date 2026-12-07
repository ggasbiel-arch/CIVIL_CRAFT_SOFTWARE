use crate::geometry::Point2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Plane {
    #[default]
    XY,
    XZ,
    YZ,
}
impl Plane {
    pub fn point(self, [u, v]: Point2, offset: f64, level: f64) -> [f64; 3] {
        match self {
            Self::XY => [u, v, level + offset],
            Self::XZ => [u, offset, level + v],
            Self::YZ => [offset, u, level + v],
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Line,
    Arc,
    Face,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sketch {
    pub id: String,
    pub level_id: String,
    pub plane: Plane,
    pub offset: f64,
    #[serde(default)]
    pub depth: f64,
    pub kind: Kind,
    pub points: Vec<Point2>,
}
fn cross(a: Point2, b: Point2, c: Point2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
pub fn distance(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn arc(a: Point2, b: Point2, c: Point2) -> Result<Vec<Point2>, String> {
    let u = [b[0] - a[0], b[1] - a[1]];
    let v = [c[0] - a[0], c[1] - a[1]];
    let det = 2. * cross(a, b, c);
    if det.abs() < 1e-7 * distance(a, b).max(distance(a, c)).max(1e-7) {
        return Err("Escolha três pontos distintos fora de uma reta.".into());
    }
    let u2 = u[0] * u[0] + u[1] * u[1];
    let v2 = v[0] * v[0] + v[1] * v[1];
    let center = [
        a[0] + (u2 * v[1] - v2 * u[1]) / det,
        a[1] + (u[0] * v2 - v[0] * u2) / det,
    ];
    let radius = distance(a, center);
    let angle = |p: Point2| (p[1] - center[1]).atan2(p[0] - center[0]);
    let mut out = vec![a];
    for (p, q) in [(a, b), (b, c)] {
        let start = angle(p);
        let sweep =
            det.signum() * ((angle(q) - start) * det.signum()).rem_euclid(std::f64::consts::TAU);
        let n = (sweep.abs() / 0.08726646).ceil().max(1.) as usize;
        for i in 1..n {
            let theta = start + sweep * (i as f64 / n as f64);
            out.push([
                center[0] + radius * theta.cos(),
                center[1] + radius * theta.sin(),
            ]);
        }
        out.push(q);
    }
    Ok(out)
}
pub fn triangles(p: &[Point2]) -> Result<Vec<[usize; 3]>, String> {
    let n = p.len();
    if !(3..=512).contains(&n) {
        return Err("Uma face requer de 3 a 512 vértices.".into());
    }
    let eps = 1e-10;
    let between = |a: Point2, b: Point2, c: Point2| {
        (0..2).all(|k| c[k] >= a[k].min(b[k]) - eps && c[k] <= a[k].max(b[k]) + eps)
    };
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        if distance(a, b) < 1e-7 {
            return Err("Aresta sem comprimento.".into());
        }
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j + 1 == n) {
                continue;
            }
            let c = p[j];
            let d = p[(j + 1) % n];
            let [u, v, w, z] = [
                cross(a, b, c),
                cross(a, b, d),
                cross(c, d, a),
                cross(c, d, b),
            ];
            if (u * v < 0. && w * z < 0.)
                || [(u, a, b, c), (v, a, b, d), (w, c, d, a), (z, c, d, b)]
                    .iter()
                    .any(|(t, x, y, p)| t.abs() < eps && between(*x, *y, *p))
            {
                return Err("O contorno da face se cruza.".into());
            }
        }
    }
    let mut ring: Vec<_> = (0..n).collect();
    let area: f64 = (1..n - 1).map(|i| cross(p[0], p[i], p[i + 1])).sum();
    if area.abs() < eps {
        return Err("Face sem área.".into());
    }
    if area < 0. {
        ring.reverse()
    }
    let mut out = vec![];
    while ring.len() > 2 {
        let m = ring.len();
        let Some((i, t)) = (0..m).find_map(|i| {
            let t = [ring[(i + m - 1) % m], ring[i], ring[(i + 1) % m]];
            let [a, b, c] = t.map(|k| p[k]);
            (cross(a, b, c) > eps
                && !ring.iter().any(|k| {
                    !t.contains(k)
                        && [cross(a, b, p[*k]), cross(b, c, p[*k]), cross(c, a, p[*k])]
                            .iter()
                            .all(|d| *d >= -eps)
                }))
            .then_some((i, t))
        }) else {
            return Err("Não foi possível triangular o contorno.".into());
        };
        out.push(t);
        ring.remove(i);
    }
    Ok(out)
}
impl Sketch {
    pub fn path(&self) -> Vec<Point2> {
        match self.kind {
            Kind::Arc if self.points.len() == 3 => {
                arc(self.points[0], self.points[1], self.points[2]).unwrap_or_default()
            }
            Kind::Face => self
                .points
                .iter()
                .copied()
                .chain(self.points.first().copied())
                .collect(),
            _ => self.points.clone(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if !self.depth.is_finite()
            || self.depth.abs() > 1e7
            || (self.kind != Kind::Face && self.depth != 0.)
            || self.id.trim().is_empty()
            || self.offset.abs() > 1e7
            || !self.offset.is_finite()
            || self
                .points
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e7)
        {
            return Err("Coordenadas de desenho inválidas.".into());
        }
        match (self.kind, self.points.as_slice()) {
            (Kind::Line, [a, b]) if distance(*a, *b) > 1e-7 => Ok(()),
            (Kind::Arc, [a, b, c]) => arc(*a, *b, *c).map(|_| ()),
            (Kind::Face, p) => triangles(p).map(|_| ()),
            _ => Err("Número ou posição de pontos inválidos.".into()),
        }
    }
}
impl Sketch {
    pub fn edges(&self, z: f64) -> Vec<[[f64; 3]; 2]> {
        let path = self.path();
        let mut out = vec![];
        let at = |p, d| self.plane.point(p, self.offset + d, z);
        for pair in path.windows(2) {
            out.push([at(pair[0], 0.), at(pair[1], 0.)]);
            if self.depth.abs() > 1e-7 {
                out.push([at(pair[0], self.depth), at(pair[1], self.depth)]);
                out.push([at(pair[0], 0.), at(pair[0], self.depth)]);
            }
        }
        out
    }
    pub fn surfaces(&self, z: f64) -> Vec<(crate::geometry::PrismFace, Vec<[f64; 3]>)> {
        use crate::geometry::PrismFace;
        if self.kind != Kind::Face {
            return vec![];
        }
        let flat = self.depth.abs() <= 1e-7;
        let mut out = vec![];
        let at = |p, d| self.plane.point(p, self.offset + d, z);
        for tri in triangles(&self.points).unwrap_or_default() {
            let points = tri.map(|i| self.points[i]);
            out.push((
                if flat {
                    PrismFace::Top
                } else {
                    PrismFace::Base
                },
                points.map(|p| at(p, 0.)).to_vec(),
            ));
            if !flat {
                out.push((PrismFace::Top, points.map(|p| at(p, self.depth)).to_vec()));
            }
        }
        if !flat {
            for i in 0..self.points.len() {
                let j = (i + 1) % self.points.len();
                let (a, b) = (self.points[i], self.points[j]);
                out.push((
                    PrismFace::Side(i, j),
                    vec![at(a, 0.), at(b, 0.), at(b, self.depth), at(a, self.depth)],
                ));
            }
        }
        out
    }
    /// Recover a simple closed boundary when independently drawn coplanar curves meet.
    pub fn close_with<'a>(&self, others: impl Iterator<Item = &'a Sketch>) -> Option<Vec<Point2>> {
        use std::collections::{HashMap, VecDeque};
        let key = |p: Point2| p.map(|v| if v == 0. { 0 } else { v.to_bits() });
        let mut path = self.path();
        let start = key(path[0]);
        let end = key(*path.last()?);
        let mut edges = vec![];
        let mut adj: HashMap<_, Vec<_>> = HashMap::new();
        for s in others.filter(|s| {
            s.plane == self.plane
                && s.level_id == self.level_id
                && (s.offset - self.offset).abs() < 1e-7
                && s.kind != Kind::Face
        }) {
            let p = s.path();
            let a = key(p[0]);
            let b = key(*p.last()?);
            let i = edges.len();
            edges.push(p);
            adj.entry(a).or_default().push((b, i, false));
            adj.entry(b).or_default().push((a, i, true));
        }
        let mut prev = HashMap::new();
        let mut queue = VecDeque::from([end]);
        prev.insert(end, None);
        while let Some(u) = queue.pop_front() {
            if u == start {
                break;
            }
            for &(v, i, rev) in adj.get(&u).into_iter().flatten() {
                if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(v) {
                    e.insert(Some((u, i, rev)));
                    queue.push_back(v);
                }
            }
        }
        let mut steps = vec![];
        let mut curr = start;
        while let Some((u, i, rev)) = *prev.get(&curr)? {
            steps.push((i, rev));
            curr = u;
        }
        for (i, rev) in steps.into_iter().rev() {
            let mut pts = edges[i].clone();
            if rev {
                pts.reverse()
            }
            path.extend(pts.into_iter().skip(1));
            if path.len() > 513 {
                return None;
            }
        }
        path.pop();
        triangles(&path).ok()?;
        Some(path)
    }
}
impl Sketch {
    /// Split a planar face along a chord with endpoints on its boundary.
    pub fn split_chord(&self, a: Point2, b: Point2) -> Option<[Vec<Point2>; 2]> {
        if self.kind != Kind::Face || self.depth != 0. || distance(a, b) < 1e-7 {
            return None;
        }
        let mut ring = vec![];
        for (i, &p) in self.points.iter().enumerate() {
            let q = self.points[(i + 1) % self.points.len()];
            ring.push(p);
            let len = distance(p, q);
            let mut extras = vec![];
            for v in [a, b] {
                let t =
                    ((v[0] - p[0]) * (q[0] - p[0]) + (v[1] - p[1]) * (q[1] - p[1])) / (len * len);
                if t > 0.
                    && t < 1.
                    && distance(v, p) > 1e-7
                    && distance(v, q) > 1e-7
                    && cross(p, q, v).abs() < 1e-7 * len
                {
                    extras.push((t, v));
                }
            }
            extras.sort_by(|u, v| u.0.total_cmp(&v.0));
            ring.extend(extras.into_iter().map(|(_, v)| v));
        }
        let loc = |v| ring.iter().position(|p| distance(*p, v) < 1e-7);
        let (i, j) = (loc(a)?, loc(b)?);
        let (i, j) = (i.min(j), i.max(j));
        let part = ring[i..=j].to_vec();
        let rest = ring[j..]
            .iter()
            .chain(&ring[..=i])
            .copied()
            .collect::<Vec<_>>();
        let area = |p: &[Point2]| {
            (1..p.len() - 1)
                .map(|k| cross(p[0], p[k], p[k + 1]))
                .sum::<f64>()
        };
        triangles(&part).ok()?;
        triangles(&rest).ok()?;
        if area(&part) * area(&rest) <= 0. {
            return None;
        }
        Some([part, rest])
    }
}
