//! Wall-hosted rectangular fittings. Width and placement are stored as distances
//! along the reference axis. World coordinates are derived for each view.
use crate::{
    Wall, geometry::Point2 as Point, kit::Shape, sketch::distance, wall_section::Section,
    walls::Opening,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fitting {
    Door,
    Window,
    #[default]
    Void,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sash {
    pub kind: Fitting,
    pub double: bool,
    pub hinge_end: bool,
    pub back: bool,
    pub frame_m: f64,
    pub plan_deg: f64,
    pub swing_deg: f64,
}

impl Default for Sash {
    fn default() -> Self {
        Fitting::Void.sash()
    }
}

impl Fitting {
    pub fn label(self) -> &'static str {
        match self {
            Self::Door => "Porta",
            Self::Window => "Janela",
            Self::Void => "Vão livre",
        }
    }

    pub fn sash(self) -> Sash {
        Sash {
            kind: self,
            double: self == Self::Window,
            hinge_end: false,
            back: false,
            frame_m: 0.05,
            plan_deg: if self == Self::Window { 45. } else { 90. },
            swing_deg: if self == Self::Door { 35. } else { 0. },
        }
    }

    pub fn opening(self, start: f64) -> Opening {
        let (width, sill, height) = match self {
            Self::Door | Self::Void => (0.9, 0., 2.1),
            Self::Window => (1.2, 1., 1.1),
        };
        Opening {
            start,
            width,
            sill,
            height,
            sash: self.sash(),
        }
    }
}

impl Sash {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn reverse(&mut self) {
        if self.kind != Fitting::Void {
            self.hinge_end = !self.hinge_end;
            self.back = !self.back;
        }
    }
}

impl Wall {
    pub(crate) fn validate_fittings(&self) -> Result<(), String> {
        if self
            .caps_m
            .iter()
            .any(|&m| m != 0. && !(0.001..=1.).contains(&m))
        {
            return Err("Use de 1 mm a 1 m no acabamento da ponta, ou zero para retirar.".into());
        }
        let vertical = self.polygon.is_empty() && matches!(self.section, Section::Vertical);
        if self.caps_m != [0., 0.] && (!vertical || self.circle_center.is_some()) {
            return Err("O acabamento requer uma parede vertical com duas pontas livres.".into());
        }
        for (i, opening) in self.openings.iter().enumerate() {
            let sash = opening.sash;
            if sash.kind == Fitting::Void {
                continue;
            }
            if !vertical {
                return Err("Portas e janelas precisam de uma parede de seção vertical. Escolha Vão livre para manter apenas o recorte.".into());
            }
            let leaves = if sash.double { 2. } else { 1. };
            if !(0.005..=0.5).contains(&sash.frame_m)
                || !(0. ..=90.).contains(&sash.plan_deg)
                || !(0. ..=90.).contains(&sash.swing_deg)
                || opening.width + 1e-9 < 2. * sash.frame_m + 0.1 * leaves
                || opening.height + 1e-9 < 2. * sash.frame_m + 0.1
            {
                return Err(format!(
                    "Abertura {} sem espaço para as folhas. Confira o marco, as medidas e os ângulos de 0° a 90°.",
                    i + 1
                ));
            }
            if self.circle().is_some_and(|(_, radius, _, _)| {
                opening.width > radius * std::f64::consts::FRAC_PI_2
            }) {
                return Err(
                    "Diminua a largura da esquadria para abranger no máximo um quarto da curva."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Station, distance to the transverse section and side of the cursor.
    fn projection(&self, at: Point) -> Option<(f64, f64, bool)> {
        let length = self.length_m();
        if !self.polygon.is_empty()
            || !length.is_finite()
            || length < 1e-7
            || !at.iter().all(|x| x.is_finite())
        {
            return None;
        }
        let station = if let Some((c, radius, start, sweep)) = self.circle() {
            let angle = (at[1] - c[1]).atan2(at[0] - c[0]);
            let a = ((angle - start) * sweep.signum()).rem_euclid(std::f64::consts::TAU);
            if a <= sweep.abs() {
                a * radius
            } else if distance(at, self.start) <= distance(at, self.end) {
                0.
            } else {
                length
            }
        } else {
            let along = (0..2)
                .map(|i| (at[i] - self.start[i]) * (self.end[i] - self.start[i]))
                .sum::<f64>();
            (along / length).clamp(0., length)
        };
        let [a, b, ..] = self.strip(0., self.thickness_m, station, station);
        let t =
            (0..2).map(|i| (at[i] - a[i]) * (b[i] - a[i])).sum::<f64>() / distance(a, b).powi(2);
        let closest = std::array::from_fn(|i| a[i] + t.clamp(0., 1.) * (b[i] - a[i]));
        let d = distance(at, closest);
        d.is_finite().then_some((station, d, t > 0.5))
    }

    pub fn fitting_distance(&self, at: Point) -> f64 {
        self.projection(at).map_or(f64::INFINITY, |(_, d, _)| d)
    }

    pub fn insert_fitting(&mut self, kind: Fitting, at: Point, height: f64) -> Result<(), String> {
        let (station, _, back) = self
            .projection(at)
            .ok_or("Escolha uma parede reta ou curva.")?;
        let mut o = kind.opening(0.);
        if !height.is_finite() || self.length_m() < o.width || o.sill + o.height > height + 1e-9 {
            return Err(format!(
                "{} requer {:.2} m livres e parede de {:.2} m de altura. Para outras medidas, use Editar parede → Aberturas.",
                kind.label(),
                o.width,
                o.sill + o.height
            ));
        }
        o.start = (station - o.width / 2.).clamp(0., self.length_m() - o.width);
        o.sash.back = kind != Fitting::Void && back;
        self.openings.push(o);
        if let Err(error) = self.validate_openings(height) {
            self.openings.pop();
            return Err(error);
        }
        Ok(())
    }

    pub fn cap_end(&mut self, at: Point) -> Result<(), String> {
        let (station, _, _) = self
            .projection(at)
            .ok_or("Escolha a ponta de uma parede reta ou curva.")?;
        let i = usize::from(station > self.length_m() / 2.);
        if self.caps_m[i] > 0. {
            return Err(
                "Esta ponta já tem acabamento. Ajuste a espessura em Editar parede.".into(),
            );
        }
        self.caps_m[i] = 0.035;
        if let Err(error) = self.validate_fittings() {
            self.caps_m[i] = 0.;
            return Err(error);
        }
        Ok(())
    }

    pub fn fitting_shape(&self, z: f64) -> Shape {
        self.fitting_shape_at(z, self.height_m)
    }

    pub fn fitting_shape_at(&self, z: f64, height: f64) -> Shape {
        let mut shape = Shape::default();
        let bottom = z + self.base_offset_m;
        for (i, depth) in self.caps_m.iter().copied().enumerate() {
            if depth > 0. {
                let s = if i == 0 { 0. } else { self.length_m() };
                let [a, b, ..] = self.strip(0., self.thickness_m, s, s);
                let scale = if i == 0 { -depth } else { depth } / distance(a, b);
                let extend =
                    |p: Point| [p[0] + scale * (a[1] - b[1]), p[1] + scale * (b[0] - a[0])];
                let corners = [a, b, extend(b), extend(a)];
                outline(&mut shape, corners);
                solid(&mut shape, corners, [bottom, bottom + height]);
            }
        }
        for o in &self.openings {
            if o.sash.kind == Fitting::Void {
                continue;
            }
            let sash = o.sash;
            let frame = sash.frame_m;
            let end = o.start + o.width;
            let lo = bottom + o.sill;
            let hi = lo + o.height;
            let left = o.start + frame;
            let right = end - frame;
            let window = sash.kind == Fitting::Window;
            // Wall strips keep jambs and rails registered to taper and curvature.
            for (start, end) in [(o.start, left), (right, end)] {
                for corners in self.strips(0., self.thickness_m, start, end) {
                    outline(&mut shape, corners);
                    solid(&mut shape, corners, [lo, hi]);
                }
            }
            for corners in self.strips(0., self.thickness_m, left, right) {
                solid(&mut shape, corners, [hi - frame, hi]);
                if window {
                    solid(&mut shape, corners, [lo, lo + frame]);
                    shape
                        .lines
                        .extend([[corners[0], corners[3]], [corners[1], corners[2]]]);
                }
            }
            let face = if sash.back { self.thickness_m } else { 0. };
            let [a, _, _, b] = self.strip(face, face, left, right);
            let mid = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let z = [if window { lo + frame } else { lo }, hi - frame];
            for hinge_end in [false, true] {
                if !sash.double && hinge_end != sash.hinge_end {
                    continue;
                }
                let (hinge, tip) = if hinge_end { (b, a) } else { (a, b) };
                let sign = if hinge_end == sash.back { 1. } else { -1. };
                leaf(
                    &mut shape,
                    hinge,
                    if sash.double { mid } else { tip },
                    sign,
                    sash,
                    z,
                );
            }
        }
        shape
    }
}

fn outline(shape: &mut Shape, ring: [Point; 4]) {
    for i in 0..4 {
        shape.lines.push([ring[i], ring[(i + 1) % 4]]);
    }
}

fn solid(shape: &mut Shape, mut ring: [Point; 4], [lo, hi]: [f64; 2]) {
    let [a, b, c, _] = ring;
    if (b[0] - a[0]) * (c[1] - a[1]) < (b[1] - a[1]) * (c[0] - a[0]) {
        ring.reverse();
    }
    let base = ring.map(|[x, y]| [x, y, lo]);
    let top = ring.map(|[x, y]| [x, y, hi]);
    shape.faces.push(base.into_iter().rev().collect());
    shape.faces.push(top.to_vec());
    for i in 0..4 {
        let j = (i + 1) % 4;
        shape.faces.push(vec![base[i], base[j], top[j], top[i]]);
    }
}

/// The symbolic swing and the modeled leaf have independent angles.
fn leaf(shape: &mut Shape, hinge: Point, tip: Point, sign: f64, sash: Sash, z: [f64; 2]) {
    let length = distance(hinge, tip);
    if length < 1e-7 {
        return;
    }
    let start = (tip[1] - hinge[1]).atan2(tip[0] - hinge[0]);
    let pt = |deg: f64, x: f64, y: f64| {
        let (s, c) = (start + sign * deg.to_radians()).sin_cos();
        [
            hinge[0] + x * c + sign * y * s,
            hinge[1] + x * s - sign * y * c,
        ]
    };
    let ring = |deg, a, b, d1, d2| {
        [
            pt(deg, a, d1),
            pt(deg, b, d1),
            pt(deg, b, d2),
            pt(deg, a, d2),
        ]
    };
    let depth = 0.035_f64.min(length * 0.15);
    outline(shape, ring(sash.plan_deg, 0., length, 0., depth));
    if sash.plan_deg > 0. {
        let n = (sash.plan_deg / 7.5).ceil().clamp(1., 12.) as usize;
        let mut previous = tip;
        for i in 1..=n {
            let p = pt(sash.plan_deg * i as f64 / n as f64, length, 0.);
            shape.lines.push([previous, p]);
            previous = p;
        }
    }
    let angle = sash.swing_deg;
    let [lo, hi] = z;
    if sash.kind == Fitting::Door {
        solid(shape, ring(angle, 0., length, 0., depth), z);
        // Projecting handle near the free edge, below mid-height on tall doors.
        let handle_z = lo + ((hi - lo) * 0.5).min(1.);
        let inset = (length * 0.2).min(0.1);
        solid(
            shape,
            ring(
                angle,
                length - inset,
                length - inset * 0.5,
                -0.035,
                depth + 0.035,
            ),
            [handle_z - 0.018, handle_z + 0.018],
        );
    } else {
        let trim = 0.035_f64.min(length * 0.2).min((hi - lo) * 0.2);
        for (a, b) in [(0., trim), (length - trim, length)] {
            solid(shape, ring(angle, a, b, 0., depth), z);
        }
        for span in [[lo, lo + trim], [hi - trim, hi]] {
            solid(shape, ring(angle, trim, length - trim, 0., depth), span);
        }
        solid(
            shape,
            ring(angle, trim, length - trim, depth * 0.4, depth * 0.6),
            [lo + trim, hi - trim],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Project, history::SolidHistory, walls::ReferenceAxis};

    fn wall() -> Wall {
        Wall {
            id: "W1".into(),
            level_id: "P0".into(),
            start: [1., 1.],
            end: [7., 1.],
            height_m: 3.,
            thickness_m: 0.2,
            ..Default::default()
        }
    }

    #[test]
    fn legacy_openings_remain_empty_and_round_trip() {
        let json = r#"{"start":1.0,"width":0.9,"sill":0.0,"height":2.1}"#;
        let mut w = wall();
        w.openings.push(serde_json::from_str(json).unwrap());
        assert_eq!(w.openings[0].sash.kind, Fitting::Void);
        assert_eq!(serde_json::to_string(&w.openings[0]).unwrap(), json);
        w.insert_fitting(Fitting::Void, [5., 1.], 3.).unwrap();
        assert_eq!(w.parts(3.).len(), 5);
        let shape = w.fitting_shape(0.);
        assert!(shape.faces.is_empty() && shape.lines.is_empty());
    }

    #[test]
    fn click_centers_on_wall_and_rejects_conflicts_atomically() {
        let mut w = wall();
        assert!(w.fitting_distance([3., 1.08]) < 1e-9);
        assert!((w.fitting_distance([3., 1.4]) - 0.3).abs() < 1e-9);
        assert!((w.fitting_distance([0., 1.]) - 1.).abs() < 1e-9);
        w.insert_fitting(Fitting::Door, [3., 0.94], 3.).unwrap();
        let d = &w.openings[0];
        assert!(d.sash.back);
        assert!((d.start + d.width * 0.5 - 2.).abs() < 1e-9);
        let old = w.clone();
        for (at, h) in [([3., 1.], 3.), ([5., 1.], 2.), ([f64::NAN, 1.], 3.)] {
            assert!(w.insert_fitting(Fitting::Window, at, h).is_err());
            assert_eq!(w, old);
        }
        w.insert_fitting(Fitting::Window, w.end, 3.).unwrap();
        let o = &w.openings[1];
        assert!((o.start + o.width - w.length_m()).abs() < 1e-9);
        assert!(o.sash.double);
        let shape = w.fitting_shape(0.);
        w.openings[1].sash.double = false;
        assert!(w.fitting_shape(0.).faces.len() < shape.faces.len());
        w.openings[1].sash.frame_m = 0.5;
        w.openings[1].height = 0.9;
        assert!(w.validate_openings(3.).is_err());
        w.openings[1].sash.frame_m = 0.05;
        w.openings[1].sash.swing_deg = f64::NAN;
        assert!(w.validate_openings(3.).is_err());
    }

    #[test]
    fn opening_angles_are_independent_and_follow_the_level() {
        let mut w = wall();
        w.base_offset_m = 0.2;
        w.insert_fitting(Fitting::Door, [3., 1.05], 3.).unwrap();
        let a = w.fitting_shape(8.);
        assert!(
            a.faces
                .iter()
                .flatten()
                .all(|p| p[2] >= 8.2 - 1e-9 && p[2] <= 10.3 + 1e-9)
        );
        assert!(a.lines.iter().flatten().any(|p| p[1] > 1.85));
        w.openings[0].sash.swing_deg = 0.;
        let b = w.fitting_shape(8.);
        assert_ne!(a.faces, b.faces);
        assert_eq!(a.lines, b.lines);
        w.openings[0].sash.plan_deg = 0.;
        let c = w.fitting_shape(8.);
        assert_eq!(b.faces, c.faces);
        assert_ne!(b.lines, c.lines);
    }

    fn vertices(w: &Wall) -> Vec<[i64; 3]> {
        let mut pts = w
            .fitting_shape(0.)
            .faces
            .into_iter()
            .flatten()
            .map(|p| p.map(|x| (x * 1e7).round() as i64))
            .collect::<Vec<_>>();
        pts.sort_unstable();
        pts
    }

    #[test]
    fn curve_preserves_frame_and_swing_when_axis_changes() {
        let mut w = wall();
        w.curve_via = Some([4., 4.]);
        w.insert_fitting(Fitting::Window, [4., 4.05], 3.).unwrap();
        let mid = w.openings[0].start + w.openings[0].width / 2.;
        assert!((mid - w.length_m() / 2.).abs() < 1e-9);
        let before = vertices(&w);
        w.reverse();
        assert_eq!(vertices(&w), before);
        w.relocate_axis(ReferenceAxis::RightFace).unwrap();
        let o = &w.openings[0];
        let p = w.strip(0., w.thickness_m, o.start, o.start + o.width);
        assert!((p[0][0] + p[3][0] - 8.).abs() < 1e-9);
        assert!(
            w.fitting_shape(0.)
                .faces
                .iter()
                .flatten()
                .flatten()
                .all(|x| x.is_finite())
        );
    }

    #[test]
    fn cap_tracks_the_selected_end_taper_and_linked_height() {
        let mut w = wall();
        w.end_thickness = Some(0.4);
        w.cap_end([7., 1.]).unwrap();
        assert!(w.cap_end([7., 1.]).is_err());
        let shape = w.fitting_shape_at(10., 4.);
        assert_eq!(shape.faces.len(), 6);
        assert_eq!(shape.lines.len(), 4);
        assert!(
            shape
                .faces
                .iter()
                .flatten()
                .any(|p| (p[0] - 7.035).abs() < 1e-9 && (p[1] - 1.2).abs() < 1e-9 && p[2] == 14.)
        );
        let before = vertices(&w);
        w.reverse();
        assert_eq!(w.caps_m, [0.035, 0.]);
        assert_eq!(before, vertices(&w));
        let mut circle = wall();
        circle.end = circle.start;
        circle.circle_center = Some(Box::new([4., 1.]));
        assert!(circle.cap_end(circle.start).is_err());
        assert_eq!(circle.caps_m, [0.; 2]);
    }

    #[test]
    fn fittings_use_the_wall_edit_history_and_persist() {
        let mut project = Project::default();
        let mut w = wall();
        project.elements.push(Element::Wall(w.clone()));
        let original = project.clone();
        let mut history = SolidHistory::default();
        w.insert_fitting(Fitting::Door, [3., 1.], 3.).unwrap();
        w.cap_end(w.end).unwrap();
        history
            .edit_element(&mut project, Some("W1"), Some(Element::Wall(w)))
            .unwrap();
        let stored = serde_json::to_string(&project).unwrap();
        history.undo(&mut project);
        assert_eq!(project, original);
        history.redo(&mut project);
        let restored: Project = serde_json::from_str(&stored).unwrap();
        assert_eq!(project, restored);
        restored.validate().unwrap();
    }
}
