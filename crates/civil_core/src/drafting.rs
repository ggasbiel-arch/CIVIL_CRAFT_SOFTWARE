//! Parametric plan marks. Control points and distances are in model metres.
//! Only the recipe belongs to the project. Screen and sheet geometry is regenerated.
use crate::kit::{Input, Part, Point, Shape};
use crate::sketch::distance;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

const EPS: f64 = 1e-7;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftTool {
    Linear,
    Radial,
    Angular,
    Level,
    Elevation,
    Text,
    Label,
    Hatch,
    Polyline,
    Spline,
    Circle,
    Ellipse,
    Hotspot,
    Axis,
    Grid,
    Revision,
    North,
    Scale,
    Section,
    Facade,
    Interior,
    Detail,
    Worksheet,
    PointLoad,
    LineLoad,
    AreaLoad,
    PointSupport,
    LineSupport,
    AreaSupport,
    StructuralLink,
}

impl DraftTool {
    pub const ALL: &'static [Self] = &[
        Self::Linear,
        Self::Radial,
        Self::Angular,
        Self::Level,
        Self::Elevation,
        Self::Text,
        Self::Label,
        Self::Hatch,
        Self::Polyline,
        Self::Spline,
        Self::Circle,
        Self::Ellipse,
        Self::Hotspot,
        Self::Axis,
        Self::Grid,
        Self::Revision,
        Self::North,
        Self::Scale,
        Self::Section,
        Self::Facade,
        Self::Interior,
        Self::Detail,
        Self::Worksheet,
        Self::PointLoad,
        Self::LineLoad,
        Self::AreaLoad,
        Self::PointSupport,
        Self::LineSupport,
        Self::AreaSupport,
        Self::StructuralLink,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "Cota linear",
            Self::Radial => "Cota radial",
            Self::Angular => "Cota angular",
            Self::Level => "Cota de nível",
            Self::Elevation => "Cota de elevação",
            Self::Text => "Texto",
            Self::Label => "Rótulo",
            Self::Hatch => "Trama",
            Self::Polyline => "Polilinha",
            Self::Spline => "Spline",
            Self::Circle => "Círculo",
            Self::Ellipse => "Elipse",
            Self::Hotspot => "Ponto quente",
            Self::Axis => "Eixo",
            Self::Grid => "Grelha",
            Self::Revision => "Nuvem de revisão",
            Self::North => "Norte",
            Self::Scale => "Escala gráfica",
            Self::Section => "Marcador de corte 2D",
            Self::Facade => "Marcador de elevação 2D",
            Self::Interior => "Elevação interior",
            Self::Detail => "Marcador de detalhe 2D",
            Self::Worksheet => "Marcador de folha 2D",
            Self::PointLoad => "Carga pontual 2D",
            Self::LineLoad => "Carga linear 2D",
            Self::AreaLoad => "Carga de área 2D",
            Self::PointSupport => "Apoio pontual 2D",
            Self::LineSupport => "Apoio linear 2D",
            Self::AreaSupport => "Apoio de área 2D",
            Self::StructuralLink => "Vínculo estrutural 2D",
        }
    }

    pub fn input(self) -> Input {
        match self {
            Self::Level
            | Self::Elevation
            | Self::Text
            | Self::Hotspot
            | Self::PointLoad
            | Self::PointSupport => Input::Point,
            Self::Angular => Input::Triple,
            Self::Ellipse
            | Self::Grid
            | Self::Revision
            | Self::Worksheet
            | Self::AreaLoad
            | Self::AreaSupport => Input::Rect,
            Self::Hatch => Input::Polygon,
            Self::Polyline | Self::Spline => Input::Path,
            _ => Input::Segment,
        }
    }

    pub fn fields(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Linear => &[("Afastamento (m)", 0.5)],
            Self::Level | Self::Elevation => &[("Desnível (m)", 0.)],
            Self::Hatch => &[("Espaçamento (m)", 0.2), ("Ângulo (°)", 45.)],
            Self::Hotspot => &[("Raio (m)", 0.12)],
            Self::Axis
            | Self::Section
            | Self::Facade
            | Self::Interior
            | Self::Detail
            | Self::Worksheet => &[("Raio do marcador (m)", 0.28)],
            Self::Grid => &[("Eixos X", 4.), ("Eixos Y", 3.)],
            Self::Revision => &[("Largura do arco (m)", 0.45)],
            Self::Scale => &[("Divisões", 4.)],
            Self::PointLoad => &[("Carga (kN)", -1.)],
            Self::LineLoad => &[("Carga (kN/m)", -1.)],
            Self::AreaLoad => &[("Carga (kN/m²)", -1.)],
            Self::PointSupport | Self::LineSupport | Self::AreaSupport => {
                &[("Altura do símbolo (m)", 0.28)]
            }
            Self::StructuralLink => &[("Raio do nó (m)", 0.11)],
            _ => &[],
        }
    }

    pub fn shape(self, p: &Part, z: f64) -> Result<Shape, String> {
        let points = &p.points;
        let values = &p.values;
        let input = self.input();
        if p.tool != crate::kit::Tool::Draft(self)
            || points.len() < input.count()
            || points.len() > 512
            || (!input.extendable() && points.len() != input.count())
            || !z.is_finite()
            || values.len() != self.fields().len()
            || points
                .iter()
                .flatten()
                .chain(values)
                .any(|v| !v.is_finite() || v.abs() > 1e7)
        {
            return Err("Confira os pontos e parâmetros do desenho.".into());
        }
        if points
            .windows(2)
            .any(|pair| distance(pair[0], pair[1]) < 1e-6)
        {
            return Err("Indique pontos diferentes para o traçado.".into());
        }
        if matches!(
            self,
            Self::Hotspot
                | Self::Axis
                | Self::Section
                | Self::Facade
                | Self::Interior
                | Self::Detail
                | Self::Worksheet
                | Self::Hatch
                | Self::Revision
                | Self::PointSupport
                | Self::LineSupport
                | Self::AreaSupport
                | Self::StructuralLink
        ) && values[0] < EPS
        {
            return Err("Use um tamanho maior que zero.".into());
        }

        let a = points[0];
        let b = points.get(1).copied().unwrap_or(a);
        let (lo, hi) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        if input == Input::Rect && (w < 1e-5 || h < 1e-5) {
            return Err("Marque dois cantos opostos para definir largura e altura.".into());
        }
        let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]], lo];
        let text = p.text.trim();
        if (!p.tool.initial_text().is_empty() && text.is_empty())
            || p.text.chars().count() > 240
            || p.text.chars().any(char::is_control)
        {
            return Err("Digite uma identificação com até 240 caracteres.".into());
        }
        let mut out = Shape::default();
        match self {
            Self::Linear => {
                let t = unit(a, b);
                let n = normal(t);
                let gap = values[0];
                let side = if gap < 0. { -1. } else { 1. };
                let start = step(a, n, gap);
                let end = step(b, n, gap);
                let mark = distance(a, b).min(1.) * 0.09;
                out.lines.push([step(start, t, -mark), step(end, t, mark)]);
                for (source, tip) in [(a, start), (b, end)] {
                    out.lines.push([source, step(tip, n, side * mark)]);
                    let diagonal = [t[0] + n[0], t[1] + n[1]];
                    out.lines
                        .push([step(tip, diagonal, -mark), step(tip, diagonal, mark)]);
                }
                out.labels.push((
                    step(mid(start, end), n, side * 0.18),
                    metres(distance(a, b)),
                ));
            }
            Self::Radial => {
                let t = unit(a, b);
                out.lines.push([a, b]);
                arrow(&mut out, b, t, (distance(a, b) * 0.3).min(0.16));
                cross(&mut out, a, 0.08);
                out.labels.push((
                    step(mid(a, b), normal(t), 0.18),
                    format!("R {}", metres(distance(a, b))),
                ));
            }
            Self::Angular => angle(&mut out, a, b, points[2])?,
            Self::Level | Self::Elevation => {
                let (x, y) = (a[0], a[1]);
                if self == Self::Level {
                    ellipse(&mut out, a, 0.14, 0.14, 24);
                    cross(&mut out, a, 0.2);
                } else {
                    path(
                        &mut out,
                        &[a, [x - 0.14, y + 0.22], [x + 0.14, y + 0.22], a],
                    );
                    out.lines.push([[x - 0.26, y], [x + 0.6, y]]);
                }
                let height = z + values[0];
                let label = format!("{height:+.3} m").replace('.', ",");
                out.labels.push(([x, y + 0.42], label));
            }
            Self::Text => out.labels.push((a, text.into())),
            Self::Label => {
                let side = if b[0] >= a[0] { 1. } else { -1. };
                let elbow = [b[0] - side * ((a[0] - b[0]).abs() * 0.4).min(0.55), b[1]];
                path(&mut out, &[a, elbow, b]);
                arrow(
                    &mut out,
                    a,
                    unit(elbow, a),
                    (distance(a, elbow) * 0.35).min(0.16),
                );
                out.labels.push(([b[0], b[1] + 0.18], text.into()));
            }
            Self::Hatch => hatch(&mut out, points, values[0], values[1])?,
            Self::Polyline => path(&mut out, points),
            Self::Spline => spline(&mut out, points),
            Self::Circle => {
                let r = distance(a, b);
                ellipse(&mut out, a, r, r, 72);
            }
            Self::Ellipse => ellipse(&mut out, mid(a, b), w * 0.5, h * 0.5, 72),
            Self::Hotspot => cross(&mut out, a, values[0]),
            Self::Axis => axis(&mut out, a, b, values[0], text, 1),
            Self::Grid => {
                let nx = integer(values[0], 2, 26)?;
                let ny = integer(values[1], 2, 26)?;
                let dx = w / (nx - 1) as f64;
                let dy = h / (ny - 1) as f64;
                let r = (dx.min(dy) * 0.35).min(0.28);
                for i in 0..nx {
                    let x = lo[0] + dx * (i as f64);
                    axis(
                        &mut out,
                        [x, lo[1]],
                        [x, hi[1]],
                        r,
                        &(i + 1).to_string(),
                        ny - 1,
                    );
                }
                for j in 0..ny {
                    let y = lo[1] + dy * (j as f64);
                    axis(
                        &mut out,
                        [lo[0], y],
                        [hi[0], y],
                        r,
                        &char::from(b'A' + j as u8).to_string(),
                        nx - 1,
                    );
                }
            }
            Self::Revision => {
                for edge in corners.windows(2) {
                    cloud(&mut out, edge[0], edge[1], values[0])?;
                }
                out.labels
                    .push(([hi[0], hi[1] + values[0].min(w) * 0.5 + 0.2], text.into()));
            }
            Self::North => {
                let t = unit(a, b);
                let n = normal(t);
                let l = distance(a, b);
                let c = step(a, t, 0.2 * l);
                path(
                    &mut out,
                    &[c, step(a, n, -0.23 * l), b, step(a, n, 0.23 * l), c, b],
                );
                out.labels.push((step(b, t, 0.24), "N".into()));
            }
            Self::Scale => {
                let div = integer(values[0], 1, 20)?;
                let t = unit(a, b);
                let n = normal(t);
                let l = distance(a, b);
                let height = (0.24 * l / div as f64).min(0.18);
                out.lines.push([a, b]);
                for i in 0..=div {
                    let d = l * (i as f64 / div as f64);
                    let base = step(a, t, d);
                    let top = step(base, n, height);
                    out.lines.push([base, top]);
                    if i < div {
                        let next = step(top, t, l / div as f64);
                        out.lines.push([top, next]);
                        if i % 2 == 0 {
                            out.lines.push([base, next]);
                        }
                    }
                    out.labels.push((step(base, n, -0.21), metres(d)));
                }
            }
            Self::Section => {
                let t = unit(a, b);
                let n = normal(t);
                let r = values[0];
                dashed(&mut out, a, b);
                for pos in [a, b] {
                    let tip = step(pos, n, 2. * r);
                    out.lines.push([pos, tip]);
                    arrow(&mut out, tip, n, r * 0.75);
                    marker(&mut out, step(pos, n, -r), r, text);
                }
            }
            Self::Facade | Self::Interior => {
                let r = values[0].min(distance(a, b) * 0.6);
                let t = unit(a, b);
                let n = normal(t);
                marker(&mut out, a, r, text);
                if self == Self::Interior {
                    out.lines.push([step(b, n, -r), step(b, n, r)]);
                }
                let base = step(a, t, r);
                path(
                    &mut out,
                    &[
                        step(base, n, -r * 0.7),
                        b,
                        step(base, n, r * 0.7),
                        step(base, n, -r * 0.7),
                    ],
                );
            }
            Self::Detail => {
                let r = distance(a, b);
                ellipse(&mut out, a, r, r, 72);
                let t = unit(a, b);
                let arm = step(b, t, values[0]);
                out.lines.push([b, arm]);
                marker(&mut out, step(arm, t, values[0]), values[0], text);
            }
            Self::PointLoad => {
                load_symbol(&mut out, a, [0., 1.], values[0], 0.64);
                out.labels.push((
                    [a[0], a[1] - values[0].signum() * 0.86],
                    load_label(values[0], "kN"),
                ));
            }
            Self::LineLoad => {
                let t = unit(a, b);
                let n = normal(t);
                let d = distance(a, b);
                let gaps = (d / 0.55).ceil().clamp(2., 48.) as usize;
                let offset = -values[0].signum() * 0.48;
                out.lines.push([a, b]);
                if values[0] != 0. {
                    out.lines.push([step(a, n, offset), step(b, n, offset)]);
                }
                for i in 0..=gaps {
                    load_symbol(
                        &mut out,
                        step(a, t, d * i as f64 / gaps as f64),
                        n,
                        values[0],
                        0.48,
                    );
                }
                out.labels.push((
                    step(mid(a, b), n, offset * 1.5),
                    load_label(values[0], "kN/m"),
                ));
            }
            Self::AreaLoad => {
                path(&mut out, &corners);
                let size = (w.min(h) * 0.18).min(0.44);
                for u in [0.15, 0.5, 0.85] {
                    for v in [0.25, 0.75] {
                        load_symbol(
                            &mut out,
                            [lo[0] + u * w, lo[1] + v * h],
                            [0., 1.],
                            values[0],
                            size,
                        );
                    }
                }
                out.labels.push((mid(a, b), load_label(values[0], "kN/m²")));
            }
            Self::PointSupport => support(&mut out, a, [1., 0.], values[0]),
            Self::LineSupport => {
                let t = unit(a, b);
                let len = distance(a, b);
                let intervals = (len / (values[0] * 2.6)).round().clamp(1., 48.) as usize;
                let height = values[0].min(len / intervals as f64 * 0.55);
                out.lines.push([a, b]);
                for i in 0..=intervals {
                    support(
                        &mut out,
                        step(a, t, len * i as f64 / intervals as f64),
                        t,
                        height,
                    );
                }
            }
            Self::AreaSupport => {
                path(&mut out, &corners);
                let nx = (w / (values[0] * 3.)).round().clamp(1., 14.) as usize;
                let ny = (h / (values[0] * 3.)).round().clamp(1., 14.) as usize;
                let dx = w / nx as f64;
                let dy = h / ny as f64;
                let height = values[0].min(dx.min(dy) * 0.5);
                for i in 0..nx {
                    for j in 0..ny {
                        let pt = [
                            lo[0] + dx * (i as f64 + 0.5),
                            lo[1] + dy * (j as f64 + 0.5) + height * 0.5,
                        ];
                        support(&mut out, pt, [1., 0.], height);
                    }
                }
            }
            Self::StructuralLink => {
                let r = values[0].min(distance(a, b) * 0.22);
                let t = unit(a, b);
                for node in [a, b] {
                    ellipse(&mut out, node, r, r, 20);
                    cross(&mut out, node, r * 0.42);
                }
                let n = normal(t);
                for side in [-1., 1.] {
                    let start = step(step(a, t, 0.96 * r), n, 0.28 * r * side);
                    let end = step(step(b, t, -0.96 * r), n, 0.28 * r * side);
                    out.lines.push([start, end]);
                }
            }
            Self::Worksheet => {
                for edge in corners.windows(2) {
                    dashed(&mut out, edge[0], edge[1]);
                }
                marker(&mut out, [hi[0], hi[1] + values[0]], values[0], text);
            }
        }
        Ok(out)
    }
}

fn integer(value: f64, min: usize, max: usize) -> Result<usize, String> {
    if value.fract() != 0. || value < min as f64 || value > max as f64 {
        return Err(format!("Digite um número inteiro entre {min} e {max}."));
    }
    Ok(value as usize)
}

fn metres(distance: f64) -> String {
    format!("{distance:.2} m").replace('.', ",")
}

fn step(a: Point, t: Point, k: f64) -> Point {
    [a[0] + t[0] * k, a[1] + t[1] * k]
}
fn unit(a: Point, b: Point) -> Point {
    let d = distance(a, b);
    [(b[0] - a[0]) / d, (b[1] - a[1]) / d]
}
fn normal(t: Point) -> Point {
    [-t[1], t[0]]
}
fn mid(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

fn path(out: &mut Shape, points: &[Point]) {
    out.lines.extend(
        points
            .windows(2)
            .filter(|p| p[0] != p[1])
            .map(|p| [p[0], p[1]]),
    );
}

fn cross(out: &mut Shape, a: Point, r: f64) {
    for t in [[1., 0.], [0., 1.]] {
        // A real vertex at the centre makes the hotspot a snap target.
        path(out, &[step(a, t, -r), a, step(a, t, r)]);
    }
}

fn arrow(out: &mut Shape, tip: Point, t: Point, size: f64) {
    let back = step(tip, t, -size);
    for sign in [-1., 1.] {
        out.lines
            .push([tip, step(back, normal(t), size * 0.36 * sign)]);
    }
}

fn ellipse(out: &mut Shape, center: Point, rx: f64, ry: f64, n: usize) {
    let start = [center[0] + rx, center[1]];
    let mut last = start;
    for i in 1..=n {
        let ang = TAU * i as f64 / n as f64;
        let next = if i == n {
            start
        } else {
            [center[0] + rx * ang.cos(), center[1] + ry * ang.sin()]
        };
        out.lines.push([last, next]);
        last = next;
    }
}

fn marker(out: &mut Shape, p: Point, r: f64, text: &str) {
    ellipse(out, p, r, r, 24);
    out.labels.push((p, text.into()));
}

fn dashed(out: &mut Shape, a: Point, b: Point) {
    dashes(out, a, b, 96);
}
fn dashes(out: &mut Shape, a: Point, b: Point, limit: usize) {
    let len = distance(a, b);
    let count = (len / 0.65).ceil().clamp(2., limit as f64) as usize;
    let pitch = len / count as f64;
    let t = unit(a, b);
    for i in 0..count {
        let start = step(a, t, pitch * i as f64);
        let end = if i + 1 == count {
            b
        } else {
            step(start, t, 0.72 * pitch)
        };
        out.lines.push([start, end]);
    }
}

fn axis(out: &mut Shape, a: Point, b: Point, r: f64, text: &str, bays: usize) {
    let t = unit(a, b);
    // Keep every grid crossing as a snap vertex even in the middle of a broken line.
    out.lines.extend([[step(a, t, -r), a], [b, step(b, t, r)]]);
    let mut start = a;
    let spacing = distance(a, b) / bays as f64;
    for i in 1..=bays {
        let end = if i == bays {
            b
        } else {
            step(a, t, i as f64 * spacing)
        };
        dashes(out, start, end, 96 / bays);
        start = end;
    }
    for p in [step(a, t, -2. * r), step(b, t, 2. * r)] {
        marker(out, p, r, text);
    }
}

// Symbols only. No calculation or analytical model is inferred from a load mark.
fn support(out: &mut Shape, tip: Point, t: Point, size: f64) {
    let n = normal(t);
    let foot = step(tip, n, -size);
    path(
        out,
        &[step(foot, t, -0.58 * size), tip, step(foot, t, 0.58 * size)],
    );
    out.lines
        .push([step(foot, t, -0.8 * size), step(foot, t, 0.8 * size)]);
    for i in [-0.5, 0., 0.5] {
        let at = step(foot, t, i * size);
        out.lines
            .push([at, step(step(at, t, -0.2 * size), n, -0.22 * size)]);
    }
}
fn load_label(value: f64, unit: &str) -> String {
    format!("{value:+} {unit}").replace('.', ",")
}

fn load_symbol(out: &mut Shape, anchor: Point, n: Point, value: f64, size: f64) {
    if value == 0. {
        cross(out, anchor, size * 0.15);
    } else {
        let direction = n.map(|v| v * value.signum());
        out.lines.push([step(anchor, direction, -size), anchor]);
        arrow(out, anchor, direction, size * 0.36);
    }
}

fn angle(out: &mut Shape, a: Point, b: Point, c: Point) -> Result<(), String> {
    if distance(a, c) < EPS {
        return Err("Marque as duas direções a partir do vértice.".into());
    }
    let u = unit(a, b);
    let v = unit(a, c);
    let start = u[1].atan2(u[0]);
    let sweep = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
    if sweep.abs() < EPS {
        return Err("As direções do ângulo coincidem.".into());
    }
    let r = distance(a, b).min(distance(a, c)) * 0.62;
    let count = (sweep.abs() / 0.08).ceil() as usize;
    let point = |f: f64, r: f64| {
        let x = start + f * sweep;
        step(a, [x.cos(), x.sin()], r)
    };
    path(out, &[b, a, c]);
    for i in 0..count {
        out.lines.push([
            point(i as f64 / count as f64, r),
            point((i + 1) as f64 / count as f64, r),
        ]);
    }
    out.labels.push((
        point(0.5, r + 0.23),
        format!("{:.1}°", sweep.to_degrees().abs()).replace('.', ","),
    ));
    Ok(())
}

// Each scanline is paired by the even-odd rule so notches stay clear.
// Half-open intersections count shared vertices once.
fn hatch(out: &mut Shape, points: &[Point], pitch: f64, degrees: f64) -> Result<(), String> {
    crate::sketch::triangles(points)?;
    let theta = degrees.rem_euclid(180.).to_radians();
    let n = [-theta.sin(), theta.cos()];
    let ordinate = |p: Point| p[0] * n[0] + p[1] * n[1];
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
        out.lines.push([a, b]);
        lo = lo.min(ordinate(a));
        hi = hi.max(ordinate(a));
    }
    let count = ((hi - lo) / pitch).floor().max(1.) as usize;
    if count > 2048 {
        return Err("Aumente o espaçamento da trama para reduzir o número de linhas.".into());
    }
    let first = (lo + hi - (count - 1) as f64 * pitch) * 0.5;
    let mut crossings = Vec::<Point>::new();
    for i in 0..count {
        crossings.clear();
        let scan = first + i as f64 * pitch;
        for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
            let y0 = ordinate(a);
            let y1 = ordinate(b);
            if (y0 <= scan && scan < y1) || (y1 <= scan && scan < y0) {
                let t = (scan - y0) / (y1 - y0);
                crossings.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
            }
        }
        let along = |p: Point| p[0] * n[1] - p[1] * n[0];
        crossings.sort_by(|a, b| along(*a).total_cmp(&along(*b)));
        for pair in crossings.as_chunks::<2>().0 {
            if distance(pair[0], pair[1]) > EPS {
                out.lines.push(*pair);
            }
        }
        if out.lines.len() > 8192 {
            return Err("Trama muito densa. Aumente o espaçamento.".into());
        }
    }
    Ok(())
}

// Cubic interpolation with chord-length knots and natural end conditions.
// Solve for second derivatives in linear time with a tridiagonal sweep.
fn spline(out: &mut Shape, p: &[Point]) {
    if p.len() == 2 {
        path(out, p);
        return;
    }
    let n = p.len();
    let h: Vec<_> = p.windows(2).map(|ab| distance(ab[0], ab[1])).collect();
    let mut diag = vec![0.; n];
    let mut d = vec![[0.; 2]; n];
    for i in 1..n - 1 {
        let left = unit(p[i - 1], p[i]);
        let right = unit(p[i], p[i + 1]);
        let denom = 2. * (h[i - 1] + h[i]) - h[i - 1] * diag[i - 1];
        diag[i] = h[i] / denom;
        d[i] =
            std::array::from_fn(|k| (6. * (right[k] - left[k]) - h[i - 1] * d[i - 1][k]) / denom);
    }
    for i in (1..n - 1).rev() {
        d[i] = step(d[i], d[i + 1], -diag[i]);
    }
    for i in 0..n - 1 {
        let mut last = p[i];
        for j in 1..=16 {
            let t = j as f64 / 16.;
            let u = 1. - t;
            let next = std::array::from_fn(|k| {
                u * p[i][k]
                    + t * p[i + 1][k]
                    + h[i] * h[i] / 6. * ((u * u * u - u) * d[i][k] + (t * t * t - t) * d[i + 1][k])
            });
            if next != last {
                out.lines.push([last, next]);
            }
            last = next;
        }
    }
}

fn cloud(out: &mut Shape, a: Point, b: Point, pitch: f64) -> Result<(), String> {
    let length = distance(a, b);
    let n = (length / pitch).ceil() as usize;
    if n > 160 {
        return Err("Aumente a largura dos arcos da nuvem.".into());
    }
    let r = length / (2. * n as f64);
    let t = unit(a, b);
    let side = normal(t);
    let mut last = a;
    for i in 0..n {
        let center = step(a, t, (2 * i + 1) as f64 * r);
        for k in 1..=8 {
            let theta = PI * k as f64 / 8.;
            let next = if k == 8 && i + 1 == n {
                b
            } else {
                step(step(center, t, -r * theta.cos()), side, -r * theta.sin())
            };
            out.lines.push([last, next]);
            last = next;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::Tool;

    fn part(tool: DraftTool, points: &[Point]) -> Part {
        Part::new(Tool::Draft(tool), points.to_vec())
    }

    #[test]
    fn each_drafting_tool_can_be_reopened_as_editable_geometry() {
        let mut names = std::collections::HashSet::new();
        for &tool in DraftTool::ALL {
            assert!(names.insert(tool.name()));
            let controls = [[0., 0.], [4., 3.], [-1., 2.]];
            let p = part(tool, &controls[..tool.input().count()]);
            let before = p.shape(4.).unwrap_or_else(|err| panic!("{tool:?}: {err}"));
            assert!(before.faces.is_empty());
            assert!(!before.lines.is_empty() || !before.labels.is_empty());
            let json = serde_json::to_string(&p).unwrap();
            let mut copy: Part = serde_json::from_str(&json).unwrap();
            assert_eq!(copy, p);
            let after = copy.shape(4.).unwrap();
            assert_eq!(before.lines, after.lines);
            assert_eq!(before.labels, after.labels);
            copy.points[0][0] = f64::NAN;
            assert!(copy.shape(0.).is_err());
        }
    }

    #[test]
    fn annotations_derive_measurements_from_control_points_and_floor() {
        let line = [[0., 0.], [3., 4.]];
        let linear = part(DraftTool::Linear, &line).shape(0.).unwrap();
        assert_eq!(linear.labels[0].1, "5,00 m");
        assert_eq!(
            part(DraftTool::Radial, &line).shape(0.).unwrap().labels[0].1,
            "R 5,00 m"
        );
        let angle = part(DraftTool::Angular, &[[2., 1.], [2., 3.], [4., 1.]]);
        assert_eq!(angle.shape(0.).unwrap().labels[0].1, "90,0°");
        for tool in [DraftTool::Level, DraftTool::Elevation] {
            let mut mark = part(tool, &[[10., 7.]]);
            mark.values[0] = -0.25;
            assert_eq!(mark.shape(0.).unwrap().labels[0].1, "-0,250 m");
            assert_eq!(mark.shape(3.).unwrap().labels[0].1, "+2,750 m");
        }
    }

    #[test]
    fn hatch_skips_notches_and_rejects_self_intersections_or_excessive_density() {
        let p = [
            [0., 0.],
            [3., 0.],
            [3., 3.],
            [2., 3.],
            [2., 1.],
            [1., 1.],
            [1., 3.],
            [0., 3.],
        ];
        let mut hatched = part(DraftTool::Hatch, &p);
        hatched.values = vec![0.5, 0.];
        let result = hatched.shape(0.).unwrap();
        assert_eq!(result.lines.len(), p.len() + 10);
        for &[a, b] in &result.lines[p.len()..] {
            assert!(a[1] < 1. || a[0] >= 2. || b[0] <= 1.);
            assert_eq!(a[1], b[1]);
        }
        hatched.values[0] = 0.00001;
        assert!(hatched.shape(0.).is_err());
        let cross = part(DraftTool::Hatch, &[[0., 0.], [3., 3.], [0., 3.], [3., 0.]]);
        assert!(cross.shape(0.).is_err());
    }

    #[test]
    fn spline_interpolates_every_anchor_even_with_unequal_spacing() {
        let p = [[0., 0.], [0.3, 1.], [1.4, -1.], [6., 2.]];
        let s = part(DraftTool::Spline, &p).shape(0.).unwrap();
        assert_eq!(s.lines.len(), 48);
        for pair in s.lines.windows(2) {
            assert_eq!(pair[0][1], pair[1][0]);
        }
        for a in p {
            assert!(s.lines.iter().any(|ab| ab.contains(&a)));
        }
        assert_eq!(
            part(DraftTool::Polyline, &p).shape(0.).unwrap().lines.len(),
            3
        );
    }

    #[test]
    fn closed_paths_regenerate_and_grid_counts_are_bounded() {
        let p = [[5., 8.], [0., 1.]];
        for tool in [DraftTool::Circle, DraftTool::Ellipse, DraftTool::Revision] {
            let shape = part(tool, &p).shape(0.).unwrap();
            assert_eq!(shape.lines[0][0], shape.lines.last().unwrap()[1]);
        }
        let mut grid = part(DraftTool::Grid, &p);
        grid.values = vec![3., 2.];
        let s = grid.shape(0.).unwrap();
        assert_eq!(s.labels.len(), 10);
        assert_eq!(s.labels[4].1, "3");
        assert_eq!(s.labels[8].1, "B");
        for n in [1., 3.3, 27., f64::INFINITY] {
            grid.values[0] = n;
            assert!(grid.shape(0.).is_err());
        }
    }

    #[test]
    fn grid_crossings_and_hotspots_offer_exact_snap_vertices() {
        let point = [2., 3.];
        let mut grid = part(DraftTool::Grid, &[[0., 0.], [4., 6.]]);
        grid.values = vec![3., 3.];
        let spot = part(DraftTool::Hotspot, &[point]);
        for p in [spot, grid] {
            let shape = p.shape(0.).unwrap();
            assert!(shape.lines.iter().filter(|ab| ab.contains(&point)).count() >= 4);
        }
    }

    #[test]
    fn support_symbols_bound_repetition_and_reject_invalid_sizes() {
        for tool in [
            DraftTool::PointSupport,
            DraftTool::LineSupport,
            DraftTool::AreaSupport,
            DraftTool::StructuralLink,
        ] {
            let mut mark = part(tool, &[[0., 0.], [1e6, 1e6]][..tool.input().count()]);
            let geometry = mark.shape(0.).unwrap();
            assert!(geometry.lines.len() < 1500);
            assert!(geometry.faces.is_empty());
            mark.values[0] = 0.;
            assert!(mark.shape(0.).is_err());
            mark.values.clear();
            assert!(tool.shape(&mark, 0.).is_err());
        }
    }

    #[test]
    fn load_annotations_retain_sign_and_units() {
        for (tool, unit) in [
            (DraftTool::PointLoad, "kN"),
            (DraftTool::LineLoad, "kN/m"),
            (DraftTool::AreaLoad, "kN/m²"),
        ] {
            let mut mark = part(tool, &[[0., 0.], [3., 4.]][..tool.input().count()]);
            let negative = mark.shape(0.).unwrap();
            assert_eq!(negative.labels[0].1, format!("-1 {unit}"));
            mark.values[0] = 2.5;
            let positive = mark.shape(0.).unwrap();
            assert_eq!(positive.labels[0].1, format!("+2,5 {unit}"));
            assert_ne!(positive.lines, negative.lines);
        }
    }
}
