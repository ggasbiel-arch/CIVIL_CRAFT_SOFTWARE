//! Modelagem por parâmetros. As faces convexas e os símbolos em planta são
//! regenerados no sistema métrico do pavimento, sem persistir cópias da malha.
use crate::kit::{Input, Layout, Part, Point, Shape};
mod roofs;
mod stairs;
use crate::sketch::{distance, triangles};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

type Vertex = [f64; 3];
const MIN: f64 = 0.0001;
const LIMIT: f64 = 1e7;

// A ordem dos parâmetros é a do arquivo do projeto. A mesma declaração gera
// o catálogo e os valores iniciais disponíveis no editor.
macro_rules! tools {
    ($($id:ident, $name:literal, $input:ident, [$($field:expr),*];)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum BuildingTool { $($id),* }

        impl BuildingTool {
            pub const ALL: &'static [Self] = &[$(Self::$id),*];
            pub fn name(self) -> &'static str {
                match self {$(Self::$id => $name),*}
            }
            pub fn input(self) -> Input {
                match self {$(Self::$id => Input::$input),*}
            }
            pub fn fields(self) -> &'static [(&'static str, f64)] {
                match self {$(Self::$id => &[$($field),*]),*}
            }
        }
    }
}

const BASE: (&str, f64) = ("Base (m)", 0.);
const ANGLE: (&str, f64) = ("Rotação (°)", 0.);
const DX: (&str, f64) = ("Deslocamento X (m)", 0.);
const DY: (&str, f64) = ("Deslocamento Y (m)", 0.);
const SLOPE: (&str, f64) = ("Inclinação (%)", 0.);
tools! {
    Column, "Pilar", Point, [
        ("Largura (m)", 0.25), ("Profundidade (m)", 0.4), ("Altura (m)", 3.), BASE, ANGLE,
        ("Topo em X (m)", 0.), ("Topo em Y (m)", 0.)];
    Beam, "Viga", Segment, [
        ("Largura (m)", 0.2), ("Altura (m)", 0.45), ("Topo inicial (m)", 3.), ("Desnível (m)", 0.)];
    Slab, "Laje", Rect, [
        ("Espessura (m)", 0.15), ("Topo (m)", 0.), ("Vão · largura (0 desativa)", 0.),
        ("Vão · comprimento (m)", 1.2), DX, DY];
    Roof, "Cobertura", Rect, [
        ("Inclinação em Y (%)", 25.), ("Espessura vertical (m)", 0.12), ("Beiral (m)", 3.),
        ("Claraboia · largura (0 desativa)", 0.), ("Claraboia · comprimento (m)", 1.2), DX, DY];
    Shell, "Membrana", Rect, [
        ("Altura do arco (m)", 1.5), ("Espessura (m)", 0.08), ("Arranque (m)", 3.)];
    Terrain, "Malha de terreno", Rect, [
        ("Sudoeste (m)", 0.), ("Sudeste (m)", 0.3), ("Nordeste (m)", 0.6), ("Noroeste (m)", 0.2),
        ("Centro (m)", 0.5), ("Profundidade da base (m)", 0.3)];
    Stair, "Escada", Segment, [
        ("Largura (m)", 1.1), ("Desnível (m)", 2.88), ("Degraus", 16.), ("Espessura da base (m)", 0.12), BASE];
    Ramp, "Rampa", Segment, [
        ("Largura (m)", 1.2), ("Desnível (m)", 0.4), ("Espessura (m)", 0.1), BASE];
    Railing, "Guarda-corpo", Path, [
        ("Altura (m)", 1.1), ("Espaçamento máximo (m)", 1.2), ("Seção do poste (m)", 0.05), BASE, ("Desnível total (m)", 0.)];
    CurtainWall, "Parede cortina", Segment, [
        ("Altura (m)", 3.), ("Colunas", 4.), ("Fileiras", 2.), ("Perfil (m)", 0.05), ("Profundidade (m)", 0.1), BASE];
    Zone, "Zona", Polygon, [("Pé-direito (m)", 2.8), BASE];
    Morph, "Forma livre", Polygon, [
        ("Altura (m)", 1.), BASE, ("Escala do topo (%)", 100.), ("Topo em X (m)", 0.), ("Topo em Y (m)", 0.)];
    Object, "Objeto (mesa)", Point, [
        ("Largura (m)", 1.6), ("Profundidade (m)", 0.8), ("Altura (m)", 0.75), BASE, ANGLE];
    Light, "Luminária", Point, [
        ("Diâmetro (m)", 0.35), ("Altura da cúpula (m)", 0.18), ("Cabo (m)", 0.5), ("Fixação (m)", 2.8)];
    Pipe, "Tubo", Path, [("Diâmetro (m)", 0.1), ("Eixo (m)", 0.5), SLOPE, ("Parede (m)", 0.004)];
    Duct, "Duto", Path, [("Largura (m)", 0.4), ("Altura (m)", 0.25), ("Eixo (m)", 2.6), SLOPE, ("Parede (m)", 0.002)];
    CableTray, "Bandeja de cabos", Path, [("Largura (m)", 0.2), ("Altura (m)", 0.08), ("Eixo (m)", 2.5), SLOPE, ("Parede (m)", 0.002)];
    Terminal, "Terminal de ar", Point, [
        ("Largura (m)", 0.6), ("Profundidade (m)", 0.3), ("Altura (m)", 0.08), ("Base (m)", 2.6), ANGLE];
    Equipment, "Equipamento de ar", Point, [
        ("Largura (m)", 0.85), ("Profundidade (m)", 0.4), ("Altura (m)", 0.6), BASE, ANGLE];
    Valve, "Válvula", Point, [("Diâmetro (m)", 0.1), ("Eixo (m)", 0.5), ANGLE];
    Truss, "Treliça", Segment, [
        ("Altura (m)", 0.65), ("Largura (m)", 0.1), ("Espessura das barras (m)", 0.05),
        ("Módulos", 6.), ("Base (m)", 3.)];
    Branch, "Ramal", Segment, [
        ("Largura do tronco (m)", 0.4), ("Largura do ramal (m)", 0.25), ("Altura (m)", 0.25),
        ("Comprimento do tronco (m)", 0.9), ("Parede (m)", 0.002), ("Eixo (m)", 2.6)];
    Outlet, "Tomada elétrica", Point, [
        ("Largura (m)", 0.08), ("Altura (m)", 0.12), ("Espessura (m)", 0.02), ("Centro (m)", 0.3), ANGLE];
    Elbow, "Cotovelo", Triple, [
        ("Diâmetro (m)", 0.1), ("Raio da curva (m)", 0.25), ("Eixo (m)", 0.5), ("Parede (m)", 0.004)];
    Transition, "Transição", Segment, [
        ("Diâmetro inicial (m)", 0.1), ("Diâmetro final (m)", 0.06), ("Parede (m)", 0.004), ("Eixo (m)", 0.5)];
}

impl BuildingTool {
    /// Largura, comprimento e deslocamentos X/Y desde o centro da peça.
    pub fn opening_fields(self) -> Option<usize> {
        match self {
            Self::Slab => Some(2),
            Self::Roof => Some(3),
            _ => None,
        }
    }

    pub fn shape(self, p: &Part, z: f64) -> Result<Shape, String> {
        use BuildingTool::*;
        let points = &p.points;
        let v = &p.values;
        let count_ok = match self.input() {
            Input::Point => points.len() == 1,
            Input::Rect | Input::Segment => points.len() == 2,
            Input::Path => (2..=64).contains(&points.len()),
            Input::Polygon => (3..=256).contains(&points.len()),
            Input::Triple => points.len() == 3,
        };
        if !Layout::choices(crate::kit::Tool::Building(self)).contains(&p.layout)
            || !count_ok
            || v.len() != self.fields().len()
            || !z.is_finite()
            || points
                .iter()
                .flatten()
                .chain(v)
                .any(|c| !c.is_finite() || c.abs() > LIMIT)
        {
            return Err(format!(
                "Verifique os pontos e parâmetros de {}.",
                self.name()
            ));
        }
        let mut s = Shape::default();
        let a = points[0];
        match self {
            Column | Object | Terminal | Equipment => fixture(&mut s, self, a, v, z)?,
            Valve | Light => round_fixture(&mut s, self, a, v, z)?,
            Beam | Stair | Ramp | CurtainWall => {
                let (frame, len) = Frame::axis(a, points[1])?;
                match self {
                    Beam => {
                        positive(&v[..2])?;
                        let r = rect(0., -v[0] / 2., len, v[0] / 2.);
                        frame.outline(&mut s, &r);
                        frame.plate(&mut s, r, z + v[2], v[3] / len, v[1]);
                    }
                    Stair if p.layout != Layout::Standard => {
                        stairs::turn(&mut s, frame, len, v, z, p.layout)?
                    }
                    Stair | Ramp => flight(&mut s, frame, len, v, z, self == Stair)?,
                    _ => curtain(&mut s, frame, len, v, z)?,
                }
            }
            Slab | Roof | Terrain | Shell => {
                let b = points[1];
                let bounds = rect(
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[0].max(b[0]),
                    a[1].max(b[1]),
                );
                positive(&[(a[0] - b[0]).abs(), (a[1] - b[1]).abs()])?;
                outline(&mut s, &bounds);
                match self {
                    Roof | Slab => deck(&mut s, self, bounds, v, z, p.layout)?,
                    Terrain => terrain(&mut s, bounds, v, z)?,
                    _ => vault(&mut s, bounds, v, z)?,
                }
            }
            Morph | Zone => polygon(&mut s, p, z, self == Zone)?,
            Railing => rail(&mut s, points, v, z)?,
            Pipe | Duct | CableTray => route(&mut s, self, points, v, z)?,
            Truss => truss(&mut s, a, points[1], v, z)?,
            Branch => branch(&mut s, points, v, z)?,
            Elbow => elbow(&mut s, points, v, z)?,
            Transition => transition(&mut s, points, v, z)?,
            Outlet => outlet(&mut s, a, v, z)?,
        }
        if s.faces
            .iter()
            .flatten()
            .flatten()
            .any(|x| !x.is_finite() || x.abs() > LIMIT)
        {
            return Err("O elemento ultrapassa os limites de coordenadas do projeto.".into());
        }
        Ok(s)
    }
}

fn positive(vals: &[f64]) -> Result<(), String> {
    if vals.iter().any(|x| *x < MIN) {
        return Err("Informe medidas positivas e pontos distintos.".into());
    }
    Ok(())
}

fn count(n: f64, max: u32, label: &str) -> Result<usize, String> {
    if n.fract() != 0. || !(1.0..=f64::from(max)).contains(&n) {
        return Err(format!("{label} exige um número inteiro de 1 a {max}."));
    }
    Ok(n as usize)
}

fn rect(x: f64, y: f64, u: f64, v: f64) -> [Point; 4] {
    [[x, y], [u, y], [u, v], [x, v]]
}
fn centered(w: f64, d: f64) -> [Point; 4] {
    rect(-w / 2., -d / 2., w / 2., d / 2.)
}
fn at([x, y]: Point, z: f64) -> Vertex {
    [x, y, z]
}
fn pairs<T: Copy>(p: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}
fn outline(s: &mut Shape, p: &[Point]) {
    s.lines.extend(pairs(p).map(|(a, b)| [a, b]));
}

// As duas seções têm a mesma orientação. As laterais têm a normal para fora.
fn sides(s: &mut Shape, lo: &[Vertex], hi: &[Vertex]) {
    for ((a, b), (c, d)) in pairs(lo).zip(pairs(hi)) {
        s.faces.push(vec![a, b, d, c]);
    }
}

fn loft(s: &mut Shape, lo: &[Vertex], hi: &[Vertex]) {
    sides(s, lo, hi);
    s.faces.push(lo.iter().rev().copied().collect());
    s.faces.push(hi.to_vec());
}

// X local acompanha a direção do gesto, Y aponta à esquerda.
#[derive(Clone, Copy)]
struct Frame {
    origin: Point,
    x: Point,
}
impl Frame {
    fn rotated(origin: Point, deg: f64) -> Self {
        let (sin, cos) = deg.to_radians().sin_cos();
        Self {
            origin,
            x: [cos, sin],
        }
    }
    fn axis(a: Point, b: Point) -> Result<(Self, f64), String> {
        let d = distance(a, b);
        positive(&[d])?;
        Ok((
            Self {
                origin: a,
                x: [(b[0] - a[0]) / d, (b[1] - a[1]) / d],
            },
            d,
        ))
    }
    fn xy(self, [x, y]: Point) -> Point {
        [
            self.origin[0] + self.x[0] * x - self.x[1] * y,
            self.origin[1] + self.x[1] * x + self.x[0] * y,
        ]
    }
    fn outline(self, s: &mut Shape, r: &[Point; 4]) {
        outline(s, &r.map(|p| self.xy(p)));
    }
    fn block(self, s: &mut Shape, r: [Point; 4], bottom: f64, h: f64) {
        self.plate(s, r, bottom + h, 0., h);
    }
    fn plate(self, s: &mut Shape, r: [Point; 4], top: f64, slope: f64, t: f64) {
        let cap = |dz: f64| r.map(|p| at(self.xy(p), top + slope * p[0] + dz));
        loft(s, &cap(-t), &cap(0.));
    }
}

fn fixture(s: &mut Shape, kind: BuildingTool, a: Point, v: &[f64], z: f64) -> Result<(), String> {
    positive(&v[..3])?;
    let (w, d, h, base, f) = (v[0], v[1], v[2], z + v[3], Frame::rotated(a, v[4]));
    let r = centered(w, d);
    f.outline(s, &r);
    let small = w.min(d).min(h);
    match kind {
        BuildingTool::Column => {
            let bottom = r.map(|p| at(f.xy(p), base));
            let top = bottom.map(|[x, y, _]| [x + v[5], y + v[6], base + h]);
            loft(s, &bottom, &top);
            if v[5] != 0. || v[6] != 0. {
                s.lines.push([a, [a[0] + v[5], a[1] + v[6]]]);
            }
            for i in 0..2 {
                s.lines.push([f.xy(r[i]), f.xy(r[i + 2])]);
            }
        }
        BuildingTool::Object => {
            let t = (0.1 * small).min(0.05);
            f.block(s, r, base + h - t, t);
            for [x, y] in r {
                let x = x - x.signum() * t * 1.5;
                let y = y - y.signum() * t * 1.5;
                let leg = rect(x - t / 2., y - t / 2., x + t / 2., y + t / 2.);
                f.block(s, leg, base, h - t);
                f.outline(s, &leg);
            }
        }
        BuildingTool::Terminal => {
            // Difusor com moldura e cinco aletas.
            let t = 0.08 * w.min(d);
            let frame = [
                rect(-w / 2., -d / 2., w / 2., -d / 2. + t),
                rect(-w / 2., d / 2. - t, w / 2., d / 2.),
                rect(-w / 2., -d / 2. + t, -w / 2. + t, d / 2. - t),
                rect(w / 2. - t, -d / 2. + t, w / 2., d / 2. - t),
            ];
            for part in frame {
                f.block(s, part, base, h);
            }
            for i in -2..=2 {
                let x = (w - 2. * t) * f64::from(i) / 5.;
                let slat = rect(x - t / 4., -d / 2. + t, x + t / 4., d / 2. - t);
                f.block(s, slat, base, h * 0.7);
                s.lines
                    .push([f.xy([x, -d / 2. + t]), f.xy([x, d / 2. - t])]);
            }
        }
        _ => {
            // Unidade externa. A grade ocupa a face frontal do gabinete.
            let t = small / 12.;
            f.block(s, r, base, h);
            for i in 1..=6 {
                let height = h * f64::from(i) / 7.;
                f.block(
                    s,
                    rect(-0.4 * w, -d / 2. - t, 0.4 * w, -d / 2.),
                    base + height - t / 2.,
                    t,
                );
            }
            f.outline(s, &rect(-0.4 * w, -d / 2. - t, 0.4 * w, -d / 2.));
            for x in [-0.3 * w, 0.3 * w] {
                s.lines.push([f.xy([x, -d / 4.]), f.xy([x, d / 4.])]);
            }
        }
    }
    Ok(())
}

fn circle(r: f64) -> [Point; 16] {
    std::array::from_fn(|i| {
        let (sin, cos) = (TAU * i as f64 / 16.).sin_cos();
        [r * cos, r * sin]
    })
}

fn round_fixture(
    s: &mut Shape,
    kind: BuildingTool,
    a: Point,
    v: &[f64],
    z: f64,
) -> Result<(), String> {
    let r = v[0] / 2.;
    positive(&[r])?;
    let ring = |radius, height| circle(radius).map(|[x, y]| at([a[0] + x, a[1] + y], height));
    if kind == BuildingTool::Light {
        positive(&v[1..3])?;
        let top = z + v[3];
        let neck = top - v[2];
        loft(s, &ring(r * 0.04, neck), &ring(r * 0.04, top));
        loft(s, &ring(r, neck - v[1]), &ring(r * 0.35, neck));
        outline(s, &circle(r).map(|[x, y]| [x + a[0], y + a[1]]));
        for sign in [-1., 1.] {
            s.lines
                .push([[a[0] - r, a[1] - r * sign], [a[0] + r, a[1] + r * sign]]);
        }
    } else {
        let f = Frame::rotated(a, v[2]);
        let axis = z + v[1];
        let flange = |x, rad| circle(rad).map(|[y, dz]| at(f.xy([x, y]), axis + dz));
        for sign in [-1., 1.] {
            let (x0, x1) = if sign > 0. {
                (0., 2. * r)
            } else {
                (-2. * r, 0.)
            };
            loft(
                s,
                &flange(x0, if sign > 0. { r * 0.65 } else { r * 1.3 }),
                &flange(x1, if sign > 0. { r * 1.3 } else { r * 0.65 }),
            );
            outline(
                s,
                &[
                    a,
                    f.xy([sign * 2. * r, -r * 1.3]),
                    f.xy([sign * 2. * r, r * 1.3]),
                ],
            );
        }
        loft(
            s,
            &ring(r * 0.18, axis + r * 0.65),
            &ring(r * 0.18, axis + 2. * r),
        );
        loft(s, &ring(r, axis + 2. * r), &ring(r, axis + 2.3 * r));
    }
    Ok(())
}

// Fecha a placa entre o contorno externo e o vão, sem sobrepor blocos.
// Os quatro trapézios deixam o furo livre na face superior e na inferior.
fn deck(
    s: &mut Shape,
    kind: BuildingTool,
    r: [Point; 4],
    v: &[f64],
    z: f64,
    layout: Layout,
) -> Result<(), String> {
    let roof = kind == BuildingTool::Roof;
    let i = if roof { 3 } else { 2 };
    let thickness = v[i - 2];
    positive(&[thickness])?;
    let [x, y] = r[0];
    let [u, w] = r[2];
    let fold = if layout != Layout::Standard {
        positive(&[v[0]])
            .map_err(|_| "Use uma inclinação positiva para o telhado com várias águas.")?;
        Some(roofs::Planes::new(r, layout, z + v[2], v[0] / 100.))
    } else {
        None
    };
    let surface = |ring: [Point; 4], dz| {
        ring.map(|p| {
            if let Some(planes) = &fold {
                return at(p, planes.height(p) + dz);
            }
            let rise = if roof { v[0] * (p[1] - y) / 100. } else { 0. };
            at(p, z + v[i - 1] + rise + dz)
        })
    };
    let bottom = surface(r, -thickness);
    let top = surface(r, 0.);
    if v[i] == 0. {
        if v[i + 1] < 0. {
            return Err("Comprimento do vão inválido.".into());
        }
        if let Some(planes) = &fold {
            planes.build(s, None, thickness);
        } else {
            loft(s, &bottom, &top);
        }
        return Ok(());
    }
    positive(&v[i..i + 2])?;
    let cx = (x + u) * 0.5 + v[i + 2];
    let cy = (y + w) * 0.5 + v[i + 3];
    let opening = centered(v[i], v[i + 1]).map(|[dx, dy]| [dx + cx, dy + cy]);
    let margin = (opening[0][0] - x)
        .min(opening[0][1] - y)
        .min(u - opening[2][0])
        .min(w - opening[2][1]);
    if margin < MIN {
        return Err("Reduza ou reposicione a abertura para caber no contorno.".into());
    }
    let margin = if let Some(planes) = &fold {
        let available = planes.clearance(opening)?;
        planes.build(s, Some(opening), thickness);
        margin.min(available)
    } else {
        margin
    };
    outline(s, &opening);
    let inner_top = surface(opening, 0.);
    let inner_base = surface(opening, -thickness);
    sides(s, &inner_top, &inner_base);
    if fold.is_none() {
        sides(s, &bottom, &top);
        for k in 0..4 {
            let j = (k + 1) % 4;
            s.seams.insert(s.faces.len(), [1, 3]);
            s.seams.insert(s.faces.len() + 1, [0, 2]);
            s.faces
                .push(vec![top[k], top[j], inner_top[j], inner_top[k]]);
            s.faces
                .push(vec![bottom[k], inner_base[k], inner_base[j], bottom[j]]);
        }
    }
    if roof {
        // Ressalto da claraboia paralelo à água da cobertura.
        let t = (margin * 0.5).min(0.05);
        let outer = centered(v[i] + 2. * t, v[i + 1] + 2. * t).map(|[dx, dy]| [dx + cx, dy + cy]);
        outline(s, &outer);
        let lip = surface(opening, 0.08);
        let rim = surface(outer, 0.08);
        let outer_base = surface(outer, 0.);
        sides(s, &outer_base, &rim);
        sides(s, &lip, &inner_top);
        for k in 0..4 {
            let j = (k + 1) % 4;
            s.seams.insert(s.faces.len(), [1, 3]);
            s.seams.insert(s.faces.len() + 1, [0, 2]);
            s.faces.push(vec![rim[k], rim[j], lip[j], lip[k]]);
            s.faces.push(vec![
                outer_base[k],
                inner_top[k],
                inner_top[j],
                outer_base[j],
            ]);
            if k < 2 {
                s.lines.push([opening[k], opening[k + 2]]);
            }
        }
    } else {
        s.lines.push([opening[0], opening[2]]);
    }
    Ok(())
}

fn terrain(s: &mut Shape, r: [Point; 4], v: &[f64], z: f64) -> Result<(), String> {
    positive(&[v[5]])?;
    let center = [(r[0][0] + r[2][0]) / 2., (r[0][1] + r[2][1]) / 2.];
    let base = v[..5].iter().copied().fold(f64::INFINITY, f64::min) - v[5];
    let lo = r.map(|p| at(p, z + base));
    let hi: [Vertex; 4] = std::array::from_fn(|i| at(r[i], z + v[i]));
    sides(s, &lo, &hi);
    s.faces.push(lo.into_iter().rev().collect());
    for i in 0..4 {
        s.faces
            .push(vec![hi[i], hi[(i + 1) % 4], at(center, z + v[4])]);
        s.lines.push([r[i], center]);
    }
    Ok(())
}

fn vault(s: &mut Shape, r: [Point; 4], v: &[f64], z: f64) -> Result<(), String> {
    let [x, y] = r[0];
    let [u, w] = r[2];
    let (height, t, base) = (v[0], v[1], z + v[2]);
    let radius = (w - y) * 0.5;
    positive(&[height, t])?;
    if height - t < MIN || radius - t < MIN {
        return Err("A membrana precisa ser mais fina que a altura e o semivão.".into());
    }
    let section = |i: usize| {
        let (sin, cos) = (PI * i as f64 / 24.).sin_cos();
        let p = |x, offset| {
            [
                x,
                y + radius - (radius - offset) * cos,
                base + (height - offset) * sin,
            ]
        };
        [p(x, t), p(x, 0.), p(u, 0.), p(u, t)]
    };
    let mut last = section(0);
    s.faces.push(last.iter().rev().copied().collect());
    for k in 1..=24 {
        let next = section(k);
        sides(s, &last, &next);
        if k % 6 == 0 && k != 24 {
            s.lines.push([[x, next[1][1]], [u, next[1][1]]]);
        }
        last = next;
    }
    s.faces.push(last.to_vec());
    Ok(())
}

// Reserve espaço para o texto horizontal mesmo quando o lance estiver na vertical.
fn label_offset(f: Frame, w: f64) -> f64 {
    w * 0.5 + 0.32 * f.x[0].abs() + 1.12 * f.x[1].abs()
}

fn flight(s: &mut Shape, f: Frame, len: f64, v: &[f64], z: f64, steps: bool) -> Result<(), String> {
    let (w, h) = (v[0], v[1]);
    let (n, t, base) = if steps {
        positive(&[h])?;
        (count(v[2], 128, "Degraus")?, v[3], z + v[4])
    } else {
        (1, v[2], z + v[3])
    };
    positive(&[w, t])?;
    let (run, rise) = (len / n as f64, h / n as f64);
    let ring = rect(0., -w / 2., len, w / 2.);
    f.outline(s, &ring);
    let point = |x, y, dz| at(f.xy([x, y]), base + dz);
    if steps {
        // Dividir a base por degrau permite ordenar as superfícies em
        // perspectiva sem que uma única placa encubra o lance inteiro.
        for i in 0..n {
            let (x, z) = (i as f64 * run, i as f64 * rise);
            let (u, r) = if i + 1 == n {
                (len, h)
            } else {
                ((i + 1) as f64 * run, (i + 1) as f64 * rise)
            };
            let [a, b, c, d, e, g] = [
                point(x, -w / 2., z),
                point(x, w / 2., z),
                point(x, -w / 2., r),
                point(x, w / 2., r),
                point(u, -w / 2., r),
                point(u, w / 2., r),
            ];
            let [lo_a, lo_b, lo_e, lo_g] = [a, b, e, g].map(|[x, y, z]| [x, y, z - t]);
            let first = i == 0;
            let last = i + 1 == n;
            s.faces.extend([vec![a, c, d, b], vec![c, e, g, d]]);
            if first {
                s.faces.push(vec![lo_b, lo_a, a, b]);
            }
            if last {
                s.faces.push(vec![lo_e, lo_g, g, e]);
            }
            // As juntas entre dois trechos do mesmo plano não são arestas
            // visíveis. Os extremos externos continuam fechados.
            for (face, prev, next) in [
                (vec![lo_a, lo_e, e, c, a], 4, 1),
                (vec![lo_g, lo_b, b, d, g], 1, 4),
                (vec![lo_b, lo_g, lo_e, lo_a], 3, 1),
            ] {
                if !first || !last {
                    s.seams.insert(
                        s.faces.len(),
                        [
                            if first { next } else { prev },
                            if last { prev } else { next },
                        ],
                    );
                }
                s.faces.push(face);
            }
            if i != 0 {
                s.lines.push([f.xy([x, -w / 2.]), f.xy([x, w / 2.])]);
            }
        }
    } else {
        f.plate(s, ring, base, h / len, t);
    }
    let tip = 0.9 * len;
    s.lines.push([f.xy([len * 0.1, 0.]), f.xy([tip, 0.])]);
    for side in [-1., 1.] {
        s.lines.push([
            f.xy([tip, 0.]),
            f.xy([tip - (w * 0.22).min(len * 0.18), w * 0.15 * side]),
        ]);
    }
    let label = if steps {
        format!("{n} degraus")
    } else {
        format!("{:.1} %", h * 100. / len).replace('.', ",")
    };
    s.labels.push((f.xy([len / 2., label_offset(f, w)]), label));
    Ok(())
}

fn curtain(s: &mut Shape, f: Frame, len: f64, v: &[f64], z: f64) -> Result<(), String> {
    let (h, n, m, t, d, start) = (
        v[0],
        count(v[1], 24, "Colunas")?,
        count(v[2], 12, "Fileiras")?,
        v[3],
        v[4],
        z + v[5],
    );
    let (dx, dz) = ((len - t) / n as f64, (h - t) / m as f64);
    positive(&[t, d])?;
    if dx - t < MIN || dz - t < MIN {
        return Err("Reduza o perfil ou o número de painéis da parede cortina.".into());
    }
    for i in 0..=n {
        let x = i as f64 * dx;
        let post = rect(x, -d / 2., x + t, d / 2.);
        f.block(s, post, start, h);
        f.outline(s, &post);
        if i < n {
            let rail = rect(x + t, -d / 2., x + dx, d / 2.);
            let panel = rect(x + t, -d * 0.08, x + dx, d * 0.08);
            f.outline(s, &panel);
            for j in 0..=m {
                let z = start + j as f64 * dz;
                f.block(s, rail, z, t);
                if j < m {
                    f.block(s, panel, z + t, dz - t);
                }
            }
        }
    }
    Ok(())
}

fn polygon(s: &mut Shape, p: &Part, z: f64, zone: bool) -> Result<(), String> {
    let v = &p.values;
    let ratio = if zone { 1. } else { v[2] / 100. };
    positive(&[v[0], ratio])?;
    let mut ring = p.points.clone();
    let signed: f64 = pairs(&ring)
        .map(|(a, b)| {
            (a[0] - ring[0][0]) * (b[1] - ring[0][1]) - (a[1] - ring[0][1]) * (b[0] - ring[0][0])
        })
        .sum();
    if signed < 0. {
        ring.reverse();
    }
    let tris = triangles(&ring)?;
    let n = ring.len();
    let center: Point = std::array::from_fn(|j| ring.iter().map(|p| p[j]).sum::<f64>() / n as f64);
    let shifted: Vec<Point> = ring
        .iter()
        .map(|p| {
            if zone {
                *p
            } else {
                std::array::from_fn(|j| center[j] + (p[j] - center[j]) * ratio + v[j + 3])
            }
        })
        .collect();
    let base: Vec<_> = ring.iter().map(|p| at(*p, z + v[1])).collect();
    let cap: Vec<_> = shifted.iter().map(|p| at(*p, z + v[1] + v[0])).collect();
    outline(s, &ring);
    if !zone && (ratio != 1. || v[3] != 0. || v[4] != 0.) {
        outline(s, &shifted);
    }
    sides(s, &base, &cap);
    let cross = |a: Point, b: Point, c: Point| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let convex = (0..n).all(|i| cross(ring[i], ring[(i + 1) % n], ring[(i + 2) % n]) > 0.);
    if convex {
        s.faces.push(base.into_iter().rev().collect());
        s.faces.push(cap);
    } else {
        for &[a, b, c] in &tris {
            s.faces.push(vec![base[c], base[b], base[a]]);
            s.faces.push(vec![cap[a], cap[b], cap[c]]);
        }
    }
    if zone {
        // Use o centro quando interno, senão o baricentro da maior orelha.
        let mut label = center;
        let mut largest = 0.;
        for [i, j, k] in tris {
            let (a, b, c) = (ring[i], ring[j], ring[k]);
            if pairs(&[a, b, c]).all(|(x, y)| cross(x, y, center) >= -1e-10) {
                label = center;
                break;
            }
            let area = cross(a, b, c);
            if area > largest {
                label = std::array::from_fn(|m| (a[m] + b[m] + c[m]) / 3.);
                largest = area;
            }
        }
        let area = signed.abs() / 2.;
        s.labels.push((
            label,
            format!(
                "{} · {}",
                p.text,
                format!("{:.2} m² · {:.2} m³", area, area * v[0]).replace('.', ",")
            ),
        ));
    }
    Ok(())
}

fn rail(s: &mut Shape, points: &[Point], v: &[f64], z: f64) -> Result<(), String> {
    let (h, pitch, t, base, rise) = (v[0], v[1], v[2], z + v[3], v[4]);
    positive(&[pitch, t])?;
    if h < 4. * t || pitch < t {
        return Err("Confira a altura e a distância entre os postes.".into());
    }
    let total: f64 = points.windows(2).map(|w| distance(w[0], w[1])).sum();
    let mut advance = 0.;
    let mut placed = 0;
    for (i, seg) in points.windows(2).enumerate() {
        let (f, len) = Frame::axis(seg[0], seg[1])?;
        let n = count((len / pitch).ceil(), 256, "Postes")?;
        placed += n;
        if placed > 256 || len / (n as f64) < t {
            return Err("Ajuste o espaçamento ou divida o guarda-corpo em trechos menores.".into());
        }
        let low = base + advance * rise / total;
        let r = rect(0., -t / 2., len, t / 2.);
        f.outline(s, &r);
        for (k, thickness) in [(1., t), (0.5, t * 0.5), (0.15, t * 0.5)] {
            f.plate(s, r, low + k * h, rise / total, thickness);
        }
        for j in usize::from(i > 0)..=n {
            let x = j as f64 * len / n as f64;
            let post = rect(x - t / 2., -t / 2., x + t / 2., t / 2.);
            f.outline(s, &post);
            f.block(s, post, low + x * rise / total, h - t / 2.);
        }
        advance += len;
    }
    Ok(())
}

// Interseção das faixas laterais na bissetriz de cada nó. Um retorno ou
// uma dobra curta que inverta uma lateral é recusado antes de gerar faces.
fn route(s: &mut Shape, kind: BuildingTool, p: &[Point], v: &[f64], z: f64) -> Result<(), String> {
    let pipe = kind == BuildingTool::Pipe;
    let tray = kind == BuildingTool::CableTray;
    let i = if pipe { 1 } else { 2 };
    let (w, h, axis, slope, t) = (
        v[0] / 2.,
        if pipe { v[0] / 2. } else { v[1] / 2. },
        z + v[i],
        v[i + 1] / 100.,
        v[i + 2],
    );
    positive(&[w, h, t])?;
    if w - t < MIN || h - t < MIN {
        return Err("Reduza a espessura da parede da instalação.".into());
    }
    let mut left = Vec::new();
    for pair in p.windows(2) {
        let x = Frame::axis(pair[0], pair[1])?.0.x;
        left.push([-x[1], x[0]]);
    }
    let mut profiles = Vec::new();
    let mut length = 0.;
    for (j, &node) in p.iter().enumerate() {
        let a = left[j.saturating_sub(1)];
        let b = left[j.min(left.len() - 1)];
        let denom = 1. + a[0] * b[0] + a[1] * b[1];
        if denom < 0.01 {
            return Err("A rota volta sobre si mesma. Suavize a curva.".into());
        }
        let miter = [(a[0] + b[0]) / denom, (a[1] + b[1]) / denom];
        if j > 0 {
            length += distance(node, p[j - 1]);
        }
        let height = axis + slope * length;
        let section =
            move |y: f64, dz: f64| [node[0] + y * miter[0], node[1] + y * miter[1], height + dz];
        profiles.push(section);
    }
    let outer = if pipe {
        circle(w).to_vec()
    } else {
        centered(2. * w, 2. * h).to_vec()
    };
    let inner = if pipe {
        circle(w - t).to_vec()
    } else {
        rect(-w + t, -h + t, w - t, if tray { h } else { h - t }).to_vec()
    };
    let edge = |v: Vertex| [v[0], v[1]];
    for (j, seg) in profiles.windows(2).enumerate() {
        let (a, b) = (seg[0], seg[1]);
        for y in [-w, w] {
            let x0 = edge(a(y, 0.));
            let x1 = edge(b(y, 0.));
            let forward = (x1[0] - x0[0]) * left[j][1] - (x1[1] - x0[1]) * left[j][0];
            if forward < MIN {
                return Err("O trecho é curto demais para esta curva e largura.".into());
            }
            s.lines.push([x0, x1]);
        }
        if tray {
            for y in [w - t, t - w] {
                s.lines.push([edge(a(y, 0.)), edge(b(y, 0.))]);
            }
        }
        for k in 0..outer.len() {
            let next = (k + 1) % outer.len();
            let sections = if tray && k == 2 {
                [(outer[2], inner[2]), (inner[3], outer[3])]
            } else {
                [(outer[k], outer[next]), (inner[next], inner[k])]
            };
            for ([y0, d0], [y1, d1]) in sections {
                let vertices = [a(y0, d0), a(y1, d1), b(y1, d1), b(y0, d0)];
                if slope != 0. && y0 != y1 && p.len() > 2 {
                    let [q, r, u, m] = vertices;
                    s.faces.extend([vec![q, r, u], vec![q, u, m]]);
                } else {
                    s.faces.push(vertices.to_vec());
                }
            }
        }
    }
    for j in [0, p.len() - 1] {
        let c = profiles[j];
        s.lines.push([edge(c(-w, 0.)), edge(c(w, 0.))]);
        for k in 0..outer.len() {
            if tray && k == 2 {
                continue;
            }
            let n = (k + 1) % outer.len();
            let mut cap = vec![outer[k], outer[n], inner[n], inner[k]];
            if j == 0 {
                cap.reverse();
            }
            s.faces
                .push(cap.into_iter().map(|[y, dz]| c(y, dz)).collect());
        }
    }
    Ok(())
}

fn truss(s: &mut Shape, a: Point, b: Point, v: &[f64], z: f64) -> Result<(), String> {
    let (f, len) = Frame::axis(a, b)?;
    let (h, w, t, n, base) = (v[0], v[1], v[2], count(v[3], 64, "Módulos")?, z + v[4]);
    positive(&[h, w, t])?;
    let span = (len - t) / n as f64;
    if h < 3. * t || span < 3. * t {
        return Err("Reduza a seção das barras ou o número de módulos.".into());
    }
    let chord = rect(0., -w / 2., len, w / 2.);
    f.outline(s, &chord);
    for z in [base, base + h - t] {
        f.block(s, chord, z, t);
    }
    for i in 0..=n {
        let x = i as f64 * span;
        let post = rect(x, -w / 2., x + t, w / 2.);
        f.block(s, post, base + t, h - 2. * t);
        f.outline(s, &post);
        if i < n {
            let section = |x, z| rect(x, -w * 0.4, x + t, w * 0.4).map(|p| at(f.xy(p), z));
            let (l, r) = (x + t, x + span - t);
            let (bottom, top) = if i % 2 == 0 { (l, r) } else { (r, l) };
            loft(s, &section(bottom, base + t), &section(top, base + h - t));
            s.lines.push([f.xy([l, 0.]), f.xy([x + span, 0.])]);
        }
    }
    Ok(())
}

fn outlet(s: &mut Shape, a: Point, v: &[f64], z: f64) -> Result<(), String> {
    positive(&v[..3])?;
    let (w, h, t, level, f) = (v[0], v[1], v[2], z + v[3], Frame::rotated(a, v[4]));
    let r = centered(w, t);
    f.outline(s, &r);
    f.block(s, r, level - h / 2., h);
    let d = w.min(h);
    let rim = rect(-d * 0.34, -t * 0.8, d * 0.34, -t * 0.5);
    f.block(s, rim, level - d * 0.24, d * 0.48);
    for [dx, dz] in [[-0.18, -0.08], [0.18, -0.08], [0., 0.09]] {
        let cap = |y| circle(d * 0.045).map(|[x, q]| at(f.xy([d * dx + x, y]), level + d * dz + q));
        loft(s, &cap(-t * 0.8), &cap(-t * 0.85));
    }
    let radius = w.max(0.15) * 0.7;
    let arc = |i: f64| {
        f.xy([
            radius * (PI * i / 12.).cos(),
            -t * 0.5 - radius * (PI * i / 12.).sin(),
        ])
    };
    for i in 0..12 {
        s.lines.push([arc(i as f64), arc((i + 1) as f64)]);
    }
    for x in [-0.2 * radius, 0.2 * radius] {
        s.lines
            .push([f.xy([x, -t / 2.]), f.xy([x, -t / 2. - radius * 0.96])]);
    }
    Ok(())
}

// Ramal em T. As bocas são abertas e as faces internas formam uma única
// cavidade. A direção do gesto é a da saída perpendicular ao tronco.
fn branch(s: &mut Shape, p: &[Point], v: &[f64], z: f64) -> Result<(), String> {
    let (f, len) = Frame::axis(p[0], p[1])?;
    let (a, b, h, l, t, axis) = (
        v[0] * 0.5,
        v[1] * 0.5,
        v[2] * 0.5,
        v[3] * 0.5,
        v[4],
        z + v[5],
    );
    positive(&[t, a - t, b - t, h - t])?;
    if l - b < MIN || len - a < MIN {
        return Err("Aumente o tronco e prolongue a derivação para além da sua borda.".into());
    }
    let ring = |d| {
        [
            [-a + d, -l],
            [a - d, -l],
            [a - d, -b + d],
            [len, -b + d],
            [len, b - d],
            [a - d, b - d],
            [a - d, l],
            [-a + d, l],
        ]
        .map(|q| f.xy(q))
    };
    let outer = ring(0.);
    let inner = ring(t);
    outline(s, &outer);
    for d in [0., t] {
        for r in [rect(-a + d, -l, a - d, l), rect(a - d, -b + d, len, b - d)] {
            for sign in [-1., 1.] {
                let mut cap = r.map(|q| at(f.xy(q), axis + sign * (h - d)));
                if (sign < 0.) != (d > 0.) {
                    cap.reverse();
                }
                s.faces.push(cap.to_vec());
            }
        }
    }
    for i in 0..8 {
        let j = (i + 1) % 8;
        let side = |r: [Point; 8], dh| {
            [
                at(r[i], axis - dh),
                at(r[j], axis - dh),
                at(r[j], axis + dh),
                at(r[i], axis + dh),
            ]
        };
        let (outside, inside) = (side(outer, h), side(inner, h - t));
        if matches!(i, 0 | 3 | 6) {
            sides(s, &outside, &inside);
        } else {
            s.faces.push(outside.to_vec());
            s.faces.push(inside.into_iter().rev().collect());
        }
    }
    Ok(())
}

fn elbow(s: &mut Shape, p: &[Point], v: &[f64], z: f64) -> Result<(), String> {
    let (u, d1) = Frame::axis(p[0], p[1])?;
    let (w, d2) = Frame::axis(p[1], p[2])?;
    let r = v[1];
    positive(&[r - v[0] * 0.5])?;
    let turn = (u.x[0] * w.x[1] - u.x[1] * w.x[0]).atan2(u.x[0] * w.x[0] + u.x[1] * w.x[1]);
    let trim = r * (turn.abs() * 0.5).tan();
    if turn.abs() < 0.01 || trim >= d1.min(d2) - MIN {
        return Err("Marque uma curva e deixe espaço para o raio do cotovelo.".into());
    }
    let signed = r * turn.signum();
    let mut path = vec![p[0]];
    let steps = (turn.abs() * 8.).ceil() as usize;
    for i in 0..=steps {
        let (sin, cos) = (turn * i as f64 / steps as f64).sin_cos();
        path.push(u.xy([d1 - trim + signed * sin, signed * (1. - cos)]));
    }
    path.push(p[2]);
    route(s, BuildingTool::Pipe, &path, &[v[0], v[2], 0., v[3]], z)
}

fn transition(s: &mut Shape, p: &[Point], v: &[f64], z: f64) -> Result<(), String> {
    let (f, len) = Frame::axis(p[0], p[1])?;
    let (a, b, t, axis) = (v[0] * 0.5, v[1] * 0.5, v[2], z + v[3]);
    positive(&[a - t, b - t, t])?;
    let ring = |x, r| circle(r).map(|[y, dz]| at(f.xy([x, y]), axis + dz));
    let (start, end) = (ring(0., a), ring(len, b));
    let (in_start, in_end) = (ring(0., a - t), ring(len, b - t));
    sides(s, &start, &end);
    sides(s, &in_end, &in_start);
    sides(s, &in_start, &start);
    sides(s, &end, &in_end);
    outline(
        s,
        &[[0., -a], [len, -b], [len, b], [0., a]].map(|q| f.xy(q)),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BuildingTool::*, *};
    use crate::kit::Tool;

    fn part(tool: BuildingTool) -> Part {
        let p = match tool.input() {
            Input::Point => vec![[0., 0.]],
            Input::Rect => vec![[6., 4.], [0., 0.]],
            Input::Segment => vec![[1., 2.], [4., 6.]],
            Input::Triple | Input::Path => vec![[0., 0.], [2., 0.], [2., 3.]],
            Input::Polygon => vec![[0., 0.], [0., 4.], [1., 4.], [1., 1.], [4., 1.], [4., 0.]],
        };
        Part::new(Tool::Building(tool), p)
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8, "{a} ≠ {b}");
    }
    fn volume(s: &Shape) -> f64 {
        let mut sum = 0.;
        for f in &s.faces {
            let a = f[0];
            for edge in f[1..].windows(2) {
                let (b, c) = (edge[0], edge[1]);
                sum += a[0] * (b[1] * c[2] - c[1] * b[2])
                    + a[1] * (b[2] * c[0] - c[2] * b[0])
                    + a[2] * (b[0] * c[1] - c[0] * b[1]);
            }
        }
        sum / 6.
    }

    #[test]
    fn tee_bend_and_truss_follow_the_selected_geometry() {
        let mut t = part(Branch);
        let (a, b, h, l, d) = (0.4, 0.25, 0.25, 0.9, 0.002);
        let outer = (l * a + (5. - a / 2.) * b) * h;
        let inner = (l * (a - 2. * d) + (5. - a / 2. + d) * (b - 2. * d)) * (h - 2. * d);
        close(volume(&t.shape(2.).unwrap()), outer - inner);
        t.values[1] = l;
        assert!(t.shape(2.).is_err());
        let mut elbow = part(Elbow);
        let q = elbow.shape(0.).unwrap();
        assert!(q.faces.iter().flatten().all(|v| v[0] < 2.1 && v[1] > -0.1));
        elbow.values[1] = 2.;
        assert!(elbow.shape(0.).is_err());
        let mut truss = part(Truss);
        assert_eq!(truss.shape(0.).unwrap().faces.len(), (2 + 7 + 6) * 6);
        truss.values[3] = 64.;
        assert!(truss.shape(0.).is_err());
    }

    #[test]
    fn catalog_round_trip_and_floor_translation() {
        for &tool in BuildingTool::ALL {
            let p = part(tool);
            let saved = serde_json::to_string(&p).unwrap();
            let restored: Part = serde_json::from_str(&saved).unwrap();
            assert_eq!(restored, p);
            let s = p.shape(0.).unwrap();
            assert!(!s.lines.is_empty(), "{tool:?}");
            assert!(volume(&s) > 1e-9, "{tool:?}");
            let elevated = restored.shape(100.).unwrap();
            assert_eq!(elevated.lines, s.lines);
            for (a, b) in s
                .faces
                .iter()
                .flatten()
                .zip(elevated.faces.iter().flatten())
            {
                assert_eq!(&a[..2], &b[..2]);
                close(b[2] - a[2], 100.);
            }
            let mut invalid = p;
            invalid.values[0] = f64::INFINITY;
            assert!(invalid.shape(0.).is_err());
        }
    }
    #[test]
    fn roof_ridge_and_hip_meet_at_the_expected_heights() {
        for (layout, x, y, peak, ridges) in [
            (Layout::GableX, 6., 4., 0.5, 1),
            (Layout::GableY, 6., 4., 0.75, 1),
            (Layout::Hip, 6., 4., 0.5, 5),
            (Layout::Hip, 4., 6., 0.5, 5),
            (Layout::Hip, 4., 4., 0.5, 4),
        ] {
            let mut p = part(Roof);
            p.points[0] = [x, y];
            p.layout = layout;
            let data = serde_json::to_string(&p).unwrap();
            let restored: Part = serde_json::from_str(&data).unwrap();
            assert_eq!(p, restored);
            let s = restored.shape(1.).unwrap();
            assert_eq!(s.lines.len(), 4 + ridges, "{layout:?}");
            close(volume(&s), x * y * p.values[1]);
            let top = s
                .faces
                .iter()
                .flatten()
                .map(|v| v[2])
                .fold(f64::NEG_INFINITY, f64::max);
            close(top, 4. + peak);
            if layout == Layout::Hip && x == y {
                assert!(s.lines[4..].iter().all(|line| line.contains(&[2., 2.])));
            }
            p.points.reverse();
            let rev = p.shape(1.).unwrap();
            assert_eq!(s.faces, rev.faces);
            assert_eq!(s.lines, rev.lines);
        }
    }
    #[test]
    fn skylight_inside_one_panel_leaves_a_closed_shell() {
        use std::collections::BTreeMap;
        for (layout, dx, dy) in [
            (Layout::GableX, 0., -1.),
            (Layout::GableY, 1.5, 0.),
            (Layout::Hip, -2., 0.),
            (Layout::Hip, 0.4, 1.),
            (Layout::Hip, 1.9, 0.),
            (Layout::Hip, 0., -1.),
        ] {
            let mut p = part(Roof);
            p.layout = layout;
            p.values[3..].copy_from_slice(&[0.6, 0.8, dx, dy]);
            let s = p.shape(4.).unwrap();
            close(
                volume(&s),
                (24. - 0.6 * 0.8) * 0.12 + (0.7 * 0.9 - 0.6 * 0.8) * 0.08,
            );
            let mut net = BTreeMap::new();
            // Every oriented edge must occur once in each direction.
            for face in &s.faces {
                for (a, b) in pairs(face) {
                    let a = a.map(|x| (x * 1e7).round() as i64);
                    let b = b.map(|x| (x * 1e7).round() as i64);
                    assert_ne!(a, b);
                    *net.entry((a, b)).or_insert(0) += 1;
                    *net.entry((b, a)).or_insert(0) -= 1;
                }
            }
            assert!(net.values().all(|&v| v == 0), "{layout:?} {dx} {dy}");
            assert!(!s.seams.is_empty());
            p.values[5] = 0.;
            p.values[6] = 0.;
            assert!(p.shape(0.).is_err());
        }
    }

    #[test]
    fn flights_keep_side_faces_and_soffit_local_to_each_tread() {
        let mut p = part(Stair);
        p.points = vec![[0., 0.], [4., 0.]];
        for n in [1, 2, 8, 16, 128] {
            p.values[2] = n as f64;
            let s = p.shape(0.).unwrap();
            close(volume(&s), 4. * 1.1 * (0.12 + 2.88 / (2. * n as f64)));
            for face in &s.faces {
                for (&a, &b) in face.iter().zip(face.iter().cycle().skip(1)) {
                    assert!((a[0] - b[0]).abs() <= 4. / n as f64 + 1e-8);
                }
            }
            assert_eq!(s.seams.len(), if n > 1 { 3 * n } else { 0 });
        }
    }
    #[test]
    fn layouts_validate_host_pitch_and_limits() {
        let mut p = part(Roof);
        assert!(!serde_json::to_string(&p).unwrap().contains("layout"));
        p.layout = Layout::Left;
        assert!(p.shape(0.).is_err());
        p.layout = Layout::GableX;
        p.values[3..].copy_from_slice(&[1., 1., 0., 0.5001]);
        assert!(p.shape(0.).is_ok());
        p.values[6] = 0.50005;
        assert!(p.shape(0.).is_err());
        p.values[3] = 0.;
        p.values[0] = -30.;
        assert!(p.shape(0.).is_err());
        p.layout = Layout::Standard;
        assert!(p.shape(0.).is_ok());
        let mut q = part(Slab);
        q.layout = Layout::Hip;
        assert!(q.shape(0.).is_err());
    }

    #[test]
    fn decks_with_holes_only_show_physical_edges() {
        use crate::{Element, Project, documentation::model_wireframe};
        for tool in [Slab, Roof] {
            let mut p = part(tool);
            p.level_id = "P0".to_owned();
            let index = tool.opening_fields().unwrap();
            p.values[index] = 1.;
            let project = Project {
                elements: vec![Element::Part(p)],
                ..Project::default()
            };
            let edges = model_wireframe(&project);
            assert!(
                edges
                    .iter()
                    .all(|e| e.start[0] == e.end[0] || e.start[1] == e.end[1])
            );
            assert!(edges.len() >= 48);
        }
    }
    #[test]
    fn openings_are_real_and_stay_inside_the_host() {
        for tool in [Slab, Roof] {
            let mut p = part(tool);
            let i = tool.opening_fields().unwrap();
            let full = volume(&p.shape(5.).unwrap());
            let t = p.values[i - 2];
            close(full, 24. * t);
            p.values[i..].copy_from_slice(&[1., 2., 1.5, -0.25]);
            let s = p.shape(5.).unwrap();
            let rim = if tool == Roof {
                (1.1 * 2.1 - 2.) * 0.08
            } else {
                0.
            };
            close(volume(&s), full - 2. * t + rim);
            assert!(s.lines.contains(&[[4., 0.75], [5., 0.75]]));
            p.values[i + 2] = 2.5;
            assert!(p.shape(5.).is_err());
        }
    }
    #[test]
    fn concave_rooms_and_tapered_morphs() {
        let mut p = part(Zone);
        p.text = "Cozinha".into();
        let s = p.shape(0.).unwrap();
        close(volume(&s), 7. * 2.8);
        assert_eq!(s.labels[0].1, "Cozinha · 7,00 m² · 19,60 m³");
        let [x, y] = s.labels[0].0;
        assert!(x < 1. || y < 1.);
        let mut morph = part(Morph);
        morph.values[2..].copy_from_slice(&[50., 1., 2.]);
        close(
            volume(&morph.shape(3.).unwrap()),
            7. * (1. + 0.5 + 0.25) / 3.,
        );
        morph.points.swap(0, 1);
        assert!(morph.shape(3.).is_err());
    }
    #[test]
    fn angled_columns_beams_and_flights_rebuild() {
        let mut p = part(Column);
        p.values[4..].copy_from_slice(&[45., 0.2, -0.3]);
        close(volume(&p.shape(0.).unwrap()), 0.25 * 0.4 * 3.);
        let mut beam = part(Beam);
        beam.values[3] = -1.;
        close(volume(&beam.shape(7.).unwrap()), 0.2 * 0.45 * 5.);
        let mut stairs = part(Stair);
        stairs.values[2] = 8.;
        close(
            volume(&stairs.shape(0.).unwrap()),
            5. * 1.1 * (0.12 + 2.88 / 16.),
        );
        stairs.values[2] = 1.5;
        assert!(stairs.shape(0.).is_err());
        let mut wall = part(CurtainWall);
        wall.values[1] = 1e5;
        assert!(wall.shape(0.).is_err());
    }
    #[test]
    fn hollow_routes_bend_and_reject_backtracking() {
        for tool in [Pipe, Duct, CableTray] {
            let mut p = part(tool);
            if tool == Duct {
                close(
                    volume(&p.shape(0.).unwrap()),
                    (0.4 * 0.25 - 0.396 * 0.246) * 5.,
                );
            }
            let i = p.values.len() - 2;
            p.values[i] = 2.;
            let s = p.shape(0.).unwrap();
            let end = s
                .faces
                .iter()
                .flatten()
                .filter(|a| a[1] == 3.)
                .map(|a| a[2])
                .fold(f64::NEG_INFINITY, f64::max);
            let radius = if tool == Pipe {
                p.values[0] * 0.5
            } else {
                p.values[1] * 0.5
            };
            close(end, p.values[i - 1] + 0.1 + radius);
            p.points[2] = p.points[0];
            assert!(p.shape(0.).is_err());
        }
    }
}
