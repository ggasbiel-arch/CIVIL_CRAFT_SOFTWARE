use crate::{Element, Project, Wall};
use serde::{Deserialize, Serialize};

type Point = [f64; 2];
const EPS_M: f64 = 1e-9;

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum ReferenceAxis {
    #[default]
    Center,
    LeftFace,
    RightFace,
    CoreLeft,
    CoreCenter,
    CoreRight,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayerRole {
    #[default]
    Structure,
    Finish,
    Insulation,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WallLayer {
    pub material: String,
    pub role: LayerRole,
    pub thickness_m: f64,
    pub priority: i32,
}
impl WallLayer {
    pub fn base(thickness_m: f64) -> Self {
        Self {
            material: "Genérico".into(),
            role: LayerRole::Structure,
            thickness_m,
            priority: 0,
        }
    }
}
impl Wall {
    pub fn effective_layers(&self) -> Vec<WallLayer> {
        if self.layers.is_empty() {
            vec![WallLayer::base(self.thickness_m)]
        } else {
            self.layers.clone()
        }
    }
    pub(crate) fn validate_layers(&self) -> Result<(), String> {
        if !self.layers.is_empty()
            && (self.layers.iter().any(|l| {
                l.material.trim().is_empty() || !l.thickness_m.is_finite() || l.thickness_m <= 0.
            }) || (self.layers.iter().map(|l| l.thickness_m).sum::<f64>() - self.thickness_m)
                .abs()
                > EPS_M)
        {
            return Err(format!("Composição de camadas inválida em {}", self.id));
        }
        Ok(())
    }
    pub fn circle(&self) -> Option<(Point, f64, f64, f64)> {
        if let Some(&c) = self.circle_center.as_deref() {
            let radius = crate::sketch::distance(c, self.start);
            return (radius.is_finite() && radius > 1e-7).then(|| {
                (
                    c,
                    radius,
                    (self.start[1] - c[1]).atan2(self.start[0] - c[0]),
                    if self.clockwise {
                        -std::f64::consts::TAU
                    } else {
                        std::f64::consts::TAU
                    },
                )
            });
        }
        let m = self.curve_via?;
        let a = self.start;
        let u = [m[0] - a[0], m[1] - a[1]];
        let v = [self.end[0] - a[0], self.end[1] - a[1]];
        let det = 2. * (u[0] * v[1] - u[1] * v[0]);
        if !det.is_finite() || det.abs() < 1e-9 {
            return None;
        }
        let u2 = u[0] * u[0] + u[1] * u[1];
        let v2 = v[0] * v[0] + v[1] * v[1];
        let c = [
            a[0] + (u2 * v[1] - v2 * u[1]) / det,
            a[1] + (u[0] * v2 - v[0] * u2) / det,
        ];
        let start = (a[1] - c[1]).atan2(a[0] - c[0]);
        let end = (self.end[1] - c[1]).atan2(self.end[0] - c[0]);
        let sweep = det.signum() * ((end - start) * det.signum()).rem_euclid(std::f64::consts::TAU);
        let r = crate::sketch::distance(c, a);
        (r.is_finite() && r > EPS_M).then_some((c, r, start, sweep))
    }
    pub(crate) fn axis_distance(&self) -> f64 {
        let mut left = None;
        let mut right = 0.;
        let mut total = 0.;
        for l in &self.layers {
            if l.role == LayerRole::Structure {
                left.get_or_insert(total);
                right = total + l.thickness_m;
            }
            total += l.thickness_m;
        }
        let l = left.unwrap_or(0.);
        let r = if left.is_some() {
            right
        } else {
            self.thickness_m
        };
        match self.axis {
            ReferenceAxis::Center => self.thickness_m / 2.,
            ReferenceAxis::LeftFace => 0.,
            ReferenceAxis::RightFace => self.thickness_m,
            ReferenceAxis::CoreLeft => l,
            ReferenceAxis::CoreCenter => (l + r) / 2.,
            ReferenceAxis::CoreRight => r,
        }
    }
    /// Move the reference axis while preserving the material boundaries and the
    /// angular positions of openings on curved walls of constant thickness.
    pub fn relocate_axis(&mut self, new: ReferenceAxis) -> Result<(), String> {
        if self.end_thickness.is_some() || !self.polygon.is_empty() {
            return Err(
                "A mudança de eixo com corpo fixo requer espessura constante e uma parede de eixo."
                    .into(),
            );
        }
        let mut next = self.clone();
        next.axis = new;
        let shift = self.axis_distance() - next.axis_distance();
        if let Some((center, r, _, sweep)) = self.circle() {
            let ratio = (r - sweep.signum() * shift) / r;
            if !ratio.is_finite() || ratio <= 1e-7 {
                return Err("O novo eixo ultrapassa o centro da curva.".into());
            }
            let move_point =
                |p: [f64; 2]| std::array::from_fn(|i| center[i] + ratio * (p[i] - center[i]));
            next.start = move_point(self.start);
            next.end = move_point(self.end);
            next.curve_via = self.curve_via.map(move_point);
            for o in &mut next.openings {
                o.start *= ratio;
                o.width *= ratio;
            }
        } else {
            let l = self.length_m();
            if l < 1e-7 {
                return Err("Eixo sem comprimento.".into());
            }
            let normal = [
                (self.start[1] - self.end[1]) / l,
                (self.end[0] - self.start[0]) / l,
            ];
            next.start = std::array::from_fn(|i| self.start[i] + shift * normal[i]);
            next.end = std::array::from_fn(|i| self.end[i] + shift * normal[i]);
        }
        *self = next;
        Ok(())
    }
    pub fn reverse(&mut self) {
        let length = self.length_m();
        if self.circle_center.is_some() {
            self.clockwise = !self.clockwise;
        }
        std::mem::swap(&mut self.start, &mut self.end);
        self.offset_m = -self.offset_m;
        self.axis = match self.axis {
            ReferenceAxis::LeftFace => ReferenceAxis::RightFace,
            ReferenceAxis::RightFace => ReferenceAxis::LeftFace,
            ReferenceAxis::CoreLeft => ReferenceAxis::CoreRight,
            ReferenceAxis::CoreRight => ReferenceAxis::CoreLeft,
            a => a,
        };
        self.layers.reverse();
        match &mut self.section {
            crate::wall_section::Section::Tilt {
                left_deg,
                right_deg,
            } => {
                let old = *left_deg;
                *left_deg = -*right_deg;
                *right_deg = -old;
            }
            crate::wall_section::Section::Profile { vertices } => {
                for p in vertices {
                    p[0] = self.thickness_m - p[0];
                }
            }
            _ => {}
        }
        if let Some(t) = self.end_thickness {
            let ratio = t / self.thickness_m;
            self.end_thickness = Some(self.thickness_m);
            self.thickness_m = t;
            for layer in &mut self.layers {
                layer.thickness_m *= ratio;
            }
        }
        self.caps_m.swap(0, 1);
        for o in &mut self.openings {
            o.start = (length - o.start - o.width).max(0.);
            o.sash.reverse();
        }
    }
    pub fn strip(&self, left: f64, right: f64, from: f64, to: f64) -> [Point; 4] {
        let length = self.length_m();
        let circle = self.circle();
        let origin = self.axis_distance();
        let point = |s: f64, t: f64| {
            let offset = self.offset_m
                + (origin - t)
                    * (1.
                        + s / length
                            * (self.end_thickness.unwrap_or(self.thickness_m) / self.thickness_m
                                - 1.));
            if let Some((c, r, start, sweep)) = circle {
                let angle = start + sweep * s / length;
                let rho = r - sweep.signum() * offset;
                [c[0] + rho * angle.cos(), c[1] + rho * angle.sin()]
            } else {
                let dx = (self.end[0] - self.start[0]) / length;
                let dy = (self.end[1] - self.start[1]) / length;
                [
                    self.start[0] + dx * s - dy * offset,
                    self.start[1] + dy * s + dx * offset,
                ]
            }
        };
        [
            point(from, left),
            point(from, right),
            point(to, right),
            point(to, left),
        ]
    }
    pub(crate) fn strips(&self, left: f64, right: f64, from: f64, to: f64) -> Vec<[Point; 4]> {
        let n = self.circle().map_or(1, |(_, _, _, s)| {
            ((to - from) / self.length_m() * s.abs() / 0.08726646)
                .ceil()
                .clamp(1., 80.) as usize
        });
        (0..n)
            .map(|i| {
                self.strip(
                    left,
                    right,
                    from + (to - from) * i as f64 / n as f64,
                    from + (to - from) * (i + 1) as f64 / n as f64,
                )
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WallFace {
    pub wall_id: String,
    pub layer: WallLayer,
    pub polygon: Vec<Point>,
}

#[derive(Default)]
pub struct WallPlanCache {
    strips: std::collections::BTreeMap<(String, usize), CachedStrip>,
}
struct CachedStrip {
    footprint: [Point; 4],
    cutters: Vec<[Point; 4]>,
    pieces: Vec<Vec<Point>>,
}
impl Project {
    pub fn set_level_elevation(&mut self, id: &str, elevation_m: f64) -> Result<bool, String> {
        let index = self
            .levels
            .iter()
            .position(|l| l.id == id)
            .ok_or("Pavimento inexistente")?;
        let old = self.levels[index].elevation_m;
        if elevation_m == old {
            return Ok(false);
        }
        self.levels[index].elevation_m = elevation_m;
        if let Err(error) = self.validate() {
            self.levels[index].elevation_m = old;
            return Err(error);
        }
        Ok(true)
    }

    pub fn wall_height(&self, wall: &Wall) -> Result<f64, String> {
        let Some(id) = &wall.top_level_id else {
            return Ok(wall.height_m);
        };
        let top = self
            .levels
            .iter()
            .find(|level| &level.id == id)
            .ok_or("Pavimento superior inexistente")?;
        let height = top.elevation_m + wall.top_offset_m
            - self.level_elevation(&wall.level_id)
            - wall.base_offset_m;
        if !height.is_finite() || height <= 0. {
            return Err("O topo deve ficar acima da base".into());
        }
        Ok(height)
    }
    pub fn level_elevation(&self, id: &str) -> f64 {
        self.levels
            .iter()
            .find(|l| l.id == id)
            .map_or(0., |l| l.elevation_m)
    }
    pub fn move_building(&mut self, name: &str, z: f64) -> Result<(), String> {
        let old = *self.buildings.get(name).ok_or("Edificação desconhecida")?;
        let mut next = self.clone();
        next.buildings.insert(name.into(), z);
        for l in &mut next.levels {
            if next.level_buildings.get(&l.id).is_some_and(|b| b == name) {
                l.elevation_m += z - old;
            }
        }
        next.refresh_markers();
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn wall_plan(&self, level: &str) -> Vec<WallFace> {
        WallPlanCache::default().update(self, level)
    }
}
impl WallPlanCache {
    pub fn update(&mut self, project: &Project, level: &str) -> Vec<WallFace> {
        let mut strips = Vec::new();
        for element in &project.elements {
            let Element::Wall(wall) = element else {
                continue;
            };
            let h = project.wall_height(wall).unwrap_or(wall.height_m);
            let cut_local = project.level_elevation(level) + 1.1
                - project.level_elevation(&wall.level_id)
                - wall.base_offset_m;
            if wall.level_id != level
                && !(wall.show_intersected_stories && cut_local >= 0. && cut_local <= h)
            {
                continue;
            }
            if !wall.polygon.is_empty() {
                for (i, t) in crate::sketch::triangles(&wall.polygon)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
                    let [a, b, c] = t.map(|i| wall.polygon[i]);
                    let d = [(a[0] + c[0]) / 2., (a[1] + c[1]) / 2.];
                    strips.push((
                        wall.id.as_str(),
                        WallLayer::base(wall.thickness_m),
                        [a, b, c, d],
                        i,
                    ));
                }
                continue;
            }
            let h = project.wall_height(wall).unwrap_or(wall.height_m);
            let cut = cut_local.clamp(0., h * 0.999999);
            let (outer, inner) = wall.section_span(h, cut).unwrap_or((0., wall.thickness_m));
            let mut openings: Vec<_> = wall
                .openings
                .iter()
                .filter(|o| o.sill <= cut && cut < o.sill + o.height)
                .map(|o| (o.start, o.start + o.width))
                .collect();
            openings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut offset = 0.;
            let mut ordinal = 0;
            for layer in wall.effective_layers() {
                let next = offset + layer.thickness_m;
                let mut from = 0.;
                for to in openings
                    .iter()
                    .map(|o| (o.0, o.1))
                    .chain(std::iter::once((wall.length_m(), wall.length_m())))
                {
                    if to.0 - from > EPS_M {
                        for quad in wall.strips(
                            outer + offset * (inner - outer) / wall.thickness_m,
                            outer + next * (inner - outer) / wall.thickness_m,
                            from,
                            to.0,
                        ) {
                            strips.push((wall.id.as_str(), layer.clone(), quad, ordinal));
                            ordinal += 1;
                        }
                    }
                    from = to.1;
                }
                offset = next;
            }
        }
        let order: std::collections::HashMap<_, _> = project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Wall(w) => Some((w.id.as_str(), w.join_order)),
                _ => None,
            })
            .collect();
        strips.sort_by(|a, b| {
            b.1.priority
                .cmp(&a.1.priority)
                .then_with(|| order[b.0].cmp(&order[a.0]))
                .then(a.0.cmp(b.0))
        });
        let bounds: Vec<_> = strips
            .iter()
            .map(|(_, _, quad, _)| {
                let mut min = quad[0];
                let mut max = quad[0];
                for point in quad {
                    for axis in 0..2 {
                        min[axis] = min[axis].min(point[axis]);
                        max[axis] = max[axis].max(point[axis]);
                    }
                }
                (min, max)
            })
            .collect();
        let mut faces = Vec::new();
        let mut previous = std::mem::take(&mut self.strips);
        for (index, (id, layer, quad, ordinal)) in strips.iter().enumerate() {
            let cutters: Vec<_> = strips[..index]
                .iter()
                .enumerate()
                .filter(|(j, (other, _, _, _))| {
                    other != id
                        && (0..2).all(|axis| {
                            bounds[*j].0[axis] < bounds[index].1[axis]
                                && bounds[index].0[axis] < bounds[*j].1[axis]
                        })
                })
                .map(|(_, strip)| strip.2)
                .collect();
            let key = (id.to_string(), *ordinal);
            let cached = previous
                .remove(&key)
                .filter(|cached| cached.footprint == *quad && cached.cutters == cutters);
            let entry = self.strips.entry(key).or_insert_with(|| {
                cached.unwrap_or_else(|| {
                    let mut pieces = vec![quad.to_vec()];
                    for clip in &cutters {
                        pieces = pieces
                            .into_iter()
                            .flat_map(|piece| subtract_quad(piece, clip))
                            .collect();
                    }
                    CachedStrip {
                        footprint: *quad,
                        cutters,
                        pieces,
                    }
                })
            });
            faces.extend(entry.pieces.iter().cloned().map(|polygon| WallFace {
                wall_id: (*id).into(),
                layer: layer.clone(),
                polygon,
            }));
        }
        faces
    }
}

// The clip is a counterclockwise convex strip. Emit the outside of each
// half-plane once, carrying only the still-covered portion to the next edge.
fn subtract_quad(polygon: Vec<Point>, clip: &[Point; 4]) -> Vec<Vec<Point>> {
    let mut inside = polygon.clone();
    let mut pieces = Vec::new();
    for i in 0..4 {
        let a = clip[i];
        let b = clip[(i + 1) % 4];
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let side = |p: Point| {
            let d = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / length;
            if d.abs() < EPS_M { 0. } else { d }
        };
        let mut keep = Vec::new();
        let mut outside = Vec::new();
        for j in 0..inside.len() {
            let p = inside[j];
            let q = inside[(j + 1) % inside.len()];
            let u = side(p);
            let v = side(q);
            if u >= 0. {
                keep.push(p);
            }
            if u <= 0. {
                outside.push(p);
            }
            if (u < 0. && v > 0.) || (u > 0. && v < 0.) {
                let t = u / (u - v);
                let cut = [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])];
                keep.push(cut);
                outside.push(cut);
            }
        }
        if keep.len() < 3 || inside.iter().all(|&p| side(p) <= 0.) {
            return vec![polygon];
        }
        if outside.len() >= 3 && inside.iter().any(|&p| side(p) < 0.) {
            pieces.push(outside);
        }
        inside = keep;
    }
    pieces
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    #[serde(default, skip_serializing_if = "crate::joinery::Sash::is_empty")]
    pub sash: crate::joinery::Sash,
    pub start: f64,
    pub width: f64,
    pub sill: f64,
    pub height: f64,
}
impl Wall {
    pub fn validate_openings(&self, h: f64) -> Result<(), String> {
        self.validate_fittings()?;
        for (i, o) in self.openings.iter().enumerate() {
            if [o.start, o.width, o.sill, o.height]
                .iter()
                .any(|v| !v.is_finite())
                || o.start < 0.
                || o.width <= 0.
                || o.start + o.width > self.length_m() + EPS_M
                || o.sill < 0.
                || o.height <= 0.
                || o.sill + o.height > h + EPS_M
            {
                return Err(format!(
                    "Abertura {} fora da parede. Confira a posição e as medidas do vão.",
                    i + 1
                ));
            }
            if self.openings[..i]
                .iter()
                .any(|p| p.start + EPS_M < o.start + o.width && o.start + EPS_M < p.start + p.width)
            {
                return Err(format!(
                    "Abertura {} sobreposta a outra. Escolha um trecho livre da parede.",
                    i + 1
                ));
            }
        }
        Ok(())
    }
    pub fn parts(&self, h: f64) -> Vec<crate::geometry::Extrusion> {
        let mut cuts: Vec<_> = self.openings.iter().collect();
        cuts.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut out = vec![];
        let mut from = 0.;
        let mut piece = |a, b, lo, hi| {
            if b - a > EPS_M && hi - lo > EPS_M {
                let profiles: Vec<_> = if self.polygon.is_empty() {
                    self.strips(0., self.thickness_m, a, b)
                        .into_iter()
                        .map(|p| p.to_vec())
                        .collect()
                } else {
                    crate::sketch::triangles(&self.polygon)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|t| t.map(|i| self.polygon[i]).to_vec())
                        .collect()
                };
                for profile in profiles {
                    out.push(crate::geometry::Extrusion {
                        id: self.id.clone(),
                        level_id: self.level_id.clone(),
                        profile,
                        height_m: hi - lo,
                        translation_m: [0., 0., self.base_offset_m + lo],
                        properties: Default::default(),
                    });
                }
            }
        };
        for o in cuts {
            piece(from, o.start, 0., h);
            piece(o.start, o.start + o.width, 0., o.sill);
            piece(o.start, o.start + o.width, o.sill + o.height, h);
            from = o.start + o.width;
        }
        piece(from, self.length_m(), 0., h);
        out
    }
}
