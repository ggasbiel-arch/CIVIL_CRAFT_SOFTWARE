use crate::{
    Wall,
    geometry::{Point2, Point3},
    sketch::triangles,
};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Section {
    #[default]
    Vertical,
    Tilt {
        left_deg: f64,
        right_deg: f64,
    },
    Logs {
        diameter: f64,
    },
    Profile {
        vertices: Vec<Point2>,
    },
}
impl Wall {
    pub fn validate_section(&self, h: f64) -> Result<(), String> {
        if !matches!(self.section, Section::Vertical) && !self.polygon.is_empty() {
            return Err("Paredes poligonais exigem seção vertical.".into());
        }
        match &self.section {
            Section::Tilt {
                left_deg,
                right_deg,
            } => {
                if [*left_deg, *right_deg]
                    .iter()
                    .any(|a| !a.is_finite() || a.abs() > 80.)
                    || self.thickness_m
                        + h * (right_deg.to_radians().tan() - left_deg.to_radians().tan())
                        <= 1e-7
                {
                    return Err("Inclinação inválida ou faces cruzadas no topo.".into());
                }
            }
            Section::Logs { diameter }
                if !diameter.is_finite() || *diameter <= 0.01 || h / diameter > 256. =>
            {
                return Err("Informe um diâmetro válido, até 256 fiadas.".into());
            }
            Section::Profile { vertices } => {
                if vertices
                    .iter()
                    .flatten()
                    .any(|v| !v.is_finite() || v.abs() > 100.)
                {
                    return Err("Perfil fora dos limites.".into());
                }
                triangles(vertices)?;
                if vertices.iter().any(|p| !(0. ..=1.).contains(&p[1])) {
                    return Err("A altura do perfil deve estar entre 0 e 1.".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn sections(&self, h: f64) -> Vec<Vec<Point2>> {
        let t = self.thickness_m;
        match &self.section {
            Section::Vertical => vec![vec![[0., 0.], [t, 0.], [t, h], [0., h]]],
            Section::Tilt {
                left_deg,
                right_deg,
            } => vec![vec![
                [0., 0.],
                [t, 0.],
                [t + h * right_deg.to_radians().tan(), h],
                [h * left_deg.to_radians().tan(), h],
            ]],
            Section::Profile { vertices } => {
                vec![vertices.iter().map(|p| [p[0], p[1] * h]).collect()]
            }
            Section::Logs { diameter } => {
                let n = (h / diameter).ceil().clamp(1., 256.) as usize;
                let mut out = vec![];
                for i in 0..n {
                    let lo = i as f64 * diameter;
                    let dz = (h - lo).min(*diameter);
                    out.push(
                        (0..16)
                            .map(|k| {
                                let a = std::f64::consts::TAU * k as f64 / 16.;
                                [t * 0.5 * (1. + a.cos()), lo + dz * 0.5 * (1. + a.sin())]
                            })
                            .collect(),
                    );
                }
                out
            }
        }
    }
    pub fn section_span(&self, h: f64, z: f64) -> Option<(f64, f64)> {
        let mut x = vec![];
        for p in self.sections(h) {
            for i in 0..p.len() {
                let a = p[i];
                let b = p[(i + 1) % p.len()];
                if (a[1] <= z && z < b[1]) || (b[1] <= z && z < a[1]) {
                    x.push(a[0] + (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]));
                }
            }
        }
        let low = x.iter().copied().reduce(f64::min)?;
        let high = x.into_iter().reduce(f64::max)?;
        Some((low, high))
    }
    pub fn surfaces(&self, h: f64, level: f64) -> Vec<Vec<Point3>> {
        let mut out = vec![];
        let mut bounds = vec![0., self.length_m()];
        for o in &self.openings {
            bounds.extend([o.start, o.start + o.width]);
        }
        bounds.sort_by(f64::total_cmp);
        bounds.dedup();
        for ends in bounds.windows(2) {
            let (a, b) = (ends[0], ends[1]);
            let mid = (a + b) / 2.;
            let opening = self
                .openings
                .iter()
                .find(|o| o.start <= mid && mid < o.start + o.width);
            let bands = opening.map_or_else(
                || vec![(0., h)],
                |o| vec![(0., o.sill), (o.sill + o.height, h)],
            );
            for section in self.sections(h) {
                // A concave profile can split into disconnected parts at the sill.
                let pieces = if opening.is_some() && matches!(self.section, Section::Profile { .. })
                {
                    triangles(&section)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|t| t.map(|i| section[i]).to_vec())
                        .collect()
                } else {
                    vec![section]
                };
                for piece in pieces {
                    for &(lo, hi) in &bands {
                        if hi - lo < 1e-8 {
                            continue;
                        }
                        let poly = clip_height(clip_height(piece.clone(), lo, true), hi, false);
                        if poly.len() < 3 {
                            continue;
                        }
                        let caps = triangles(&poly).unwrap_or_default();
                        if caps.is_empty() {
                            continue;
                        }
                        let steps = self.circle().map_or(1, |(_, _, _, sweep)| {
                            ((b - a) / self.length_m() * sweep.abs() / 0.08726646)
                                .ceil()
                                .clamp(1., 80.) as usize
                        });
                        let at = |i: usize| {
                            let along = a + (b - a) * i as f64 / steps as f64;
                            poly.iter()
                                .map(|p| {
                                    let xy = self.strip(p[0], p[0], along, along)[0];
                                    [xy[0], xy[1], level + self.base_offset_m + p[1]]
                                })
                                .collect::<Vec<_>>()
                        };
                        let mut previous = at(0);
                        for t in &caps {
                            out.push(t.map(|j| previous[j]).to_vec());
                        }
                        for i in 1..=steps {
                            let next = at(i);
                            for j in 0..poly.len() {
                                let k = (j + 1) % poly.len();
                                out.push(vec![previous[j], previous[k], next[k], next[j]]);
                            }
                            previous = next;
                        }
                        for t in &caps {
                            out.push(t.map(|j| previous[j]).to_vec());
                        }
                    }
                }
            }
        }
        out
    }
}
fn clip_height(p: Vec<Point2>, z: f64, above: bool) -> Vec<Point2> {
    let mut out = vec![];
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        let da = a[1] - z;
        let db = b[1] - z;
        if (above && da >= 0.) || (!above && da <= 0.) {
            out.push(a);
        }
        if da * db < 0. {
            out.push([a[0] + (b[0] - a[0]) * da / (da - db), z]);
        }
    }
    out
}
impl Wall {
    /// Integrate transverse area along the wall axis. Taper is linear along
    /// length. On a circle the radial Jacobian is linear across each section.
    pub fn volume_m3(&self, h: f64) -> f64 {
        fn area_moment(p: &[Point2]) -> (f64, f64) {
            let mut twice = 0.;
            let mut moment = 0.;
            for i in 0..p.len() {
                let a = p[i];
                let b = p[(i + 1) % p.len()];
                let c = a[0] * b[1] - b[0] * a[1];
                twice += c;
                moment += (a[0] + b[0]) * c;
            }
            (twice.abs() / 2., twice.signum() * moment / 6.)
        }
        if !self.polygon.is_empty() {
            return area_moment(&self.polygon).0 * h;
        }
        let len = self.length_m();
        let curvature = self.circle().map_or(0., |(_, r, _, s)| s.signum() / r);
        let integrate = |a: f64, b: f64, area: f64, moment: f64| {
            let f = |s: f64| {
                let scale = 1.
                    + s / len
                        * (self.end_thickness.unwrap_or(self.thickness_m) / self.thickness_m - 1.);
                scale
                    * (area * (1. - curvature * (self.offset_m + self.axis_distance() * scale))
                        + curvature * scale * moment)
            };
            (b - a) * (f(a) + 4. * f((a + b) / 2.) + f(b)) / 6.
        };
        let mut volume = 0.;
        for poly in self.sections(h) {
            let (a, m) = area_moment(&poly);
            volume += integrate(0., len, a, m);
            for o in &self.openings {
                for t in triangles(&poly).unwrap_or_default() {
                    let cut = clip_height(
                        clip_height(t.map(|j| poly[j]).to_vec(), o.sill, true),
                        o.sill + o.height,
                        false,
                    );
                    let (a, m) = area_moment(&cut);
                    volume -= integrate(o.start, o.start + o.width, a, m);
                }
            }
        }
        volume.max(0.)
    }
}
