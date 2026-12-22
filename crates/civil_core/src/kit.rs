//! Parametric parts. Persist the construction data, derive drawings and meshes on demand.
use crate::{
    building::BuildingTool,
    drafting::DraftTool,
    navigation::{Camera, ProjectionMode},
};
use serde::{Deserialize, Serialize};
pub type Point = [f64; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Point,
    Segment,
    Rect,
    Triple,
    Path,
    Polygon,
}
impl Input {
    pub fn count(self) -> usize {
        match self {
            Self::Point => 1,
            Self::Segment | Self::Rect | Self::Path => 2,
            Self::Triple | Self::Polygon => 3,
        }
    }
    pub fn extendable(self) -> bool {
        matches!(self, Self::Path | Self::Polygon)
    }
}
#[derive(Default, Debug)]
pub struct Shape {
    pub faces: Vec<Vec<[f64; 3]>>,
    /// Temporary join edges between coplanar sections of the same surface.
    /// Each entry names the two edge starts in that face's original winding.
    pub seams: std::collections::BTreeMap<usize, [usize; 2]>,
    pub lines: Vec<[Point; 2]>,
    pub labels: Vec<(Point, String)>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "family", content = "kind", rename_all = "snake_case")]
pub enum Tool {
    Building(BuildingTool),
    Draft(DraftTool),
    Figure,
    Camera,
}
impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Building(t) => t.name(),
            Self::Draft(t) => t.name(),
            Self::Figure => "Figura",
            Self::Camera => "Câmera",
        }
    }
    pub fn input(self) -> Input {
        match self {
            Self::Building(t) => t.input(),
            Self::Draft(t) => t.input(),
            Self::Figure => Input::Rect,
            Self::Camera => Input::Segment,
        }
    }
    pub fn fields(self) -> &'static [(&'static str, f64)] {
        match self {
            Self::Building(t) => t.fields(),
            Self::Draft(t) => t.fields(),
            Self::Figure => &[],
            Self::Camera => &[
                ("Altura do olhar (m)", 1.6),
                ("Altura do alvo (m)", 1.45),
                ("Campo de visão (°)", 55.),
            ],
        }
    }
    pub fn initial_text(self) -> &'static str {
        use DraftTool::*;
        match self {
            Self::Building(BuildingTool::Zone) => "Ambiente",
            Self::Camera => "Perspectiva",
            Self::Draft(t) => match t {
                Text => "Texto",
                Label => "Nota",
                Axis | Section => "A",
                Revision => "R1",
                Facade => "F1",
                Interior => "EI1",
                Detail => "01",
                Worksheet => "FT1",
                _ => "",
            },
            _ => "",
        }
    }
}
/// Optional plan geometry, independent of dimensions. Files without this
/// field retain the original single-plane roof or straight flight.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Standard,
    GableX,
    GableY,
    Hip,
    Left,
    Right,
    ReturnLeft,
    ReturnRight,
}
impl Layout {
    fn standard(&self) -> bool {
        *self == Self::Standard
    }
    pub fn choices(tool: Tool) -> &'static [Self] {
        use Layout::*;
        match tool {
            Tool::Building(BuildingTool::Roof) => &[Standard, GableX, GableY, Hip],
            Tool::Building(BuildingTool::Stair) => {
                &[Standard, Left, Right, ReturnLeft, ReturnRight]
            }
            _ => &[Standard],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub level_id: String,
    pub tool: Tool,
    #[serde(default, skip_serializing_if = "Layout::standard")]
    pub layout: Layout,
    pub points: Vec<Point>,
    pub values: Vec<f64>,
    pub text: String,
    #[serde(default)]
    pub color: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<crate::figure::Figure>,
}
impl Part {
    pub fn new(tool: Tool, points: Vec<Point>) -> Self {
        Self {
            id: "parte".into(),
            level_id: "P0".into(),
            tool,
            layout: Layout::Standard,
            points,
            values: tool.fields().iter().map(|f| f.1).collect(),
            text: tool.initial_text().into(),
            color: None,
            figure: None,
        }
    }
    pub fn viewpoint(&self, z: f64) -> Result<crate::navigation::Viewpoint, String> {
        use crate::drafting::DraftTool as D;
        use crate::navigation::{Viewpoint, ViewpointKind};
        let p = self;
        let &[a, b] = p.points.as_slice() else {
            return Err("Marque dois pontos para a vista.".into());
        };

        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let mut camera = Camera::default();
        let mut crop = None;
        let (kind, title) = match p.tool {
            Tool::Camera => {
                camera = p.camera(z)?;
                (ViewpointKind::ThreeD, "Câmera")
            }
            Tool::Draft(D::Section) => {
                camera.yaw_deg = (-dy).atan2(dx).to_degrees();
                (ViewpointKind::Section, "Corte")
            }
            Tool::Draft(D::Facade | D::Interior) => {
                camera.yaw_deg = dx.atan2(dy).to_degrees();
                (
                    ViewpointKind::Elevation,
                    if p.tool == Tool::Draft(D::Interior) {
                        "Elevação interior"
                    } else {
                        "Elevação"
                    },
                )
            }
            Tool::Draft(D::Detail) => {
                let r = dx.hypot(dy);
                crop = Some([[a[0] - r, a[1] - r], [a[0] + r, a[1] + r]]);
                (ViewpointKind::Detail, "Detalhe")
            }
            Tool::Draft(D::Worksheet) => {
                crop = Some([
                    [a[0].min(b[0]), a[1].min(b[1])],
                    [a[0].max(b[0]), a[1].max(b[1])],
                ]);
                (ViewpointKind::Detail, "Folha de trabalho")
            }
            _ => return Err("Escolha um marcador de vista.".into()),
        };
        let name = format!("{title} · {}", p.text);

        Ok(Viewpoint {
            id: self.id.clone(),
            title: name,
            kind,
            level_id: Some(self.level_id.clone()),
            marker: [a[0], a[1], z],
            source: Some(self.id.clone()),
            depth_m: (p.tool == Tool::Draft(D::Interior)).then(|| dx.hypot(dy)),
            camera,
            crop,
        })
    }
    pub fn camera(&self, z: f64) -> Result<Camera, String> {
        let (&[a, b], &[eye, target, angle]) = (self.points.as_slice(), self.values.as_slice())
        else {
            return Err("Marque a câmera e o alvo.".into());
        };
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let dz = target - eye;
        let cam = Camera {
            target: [b[0], b[1], z + target],
            projection: ProjectionMode::Perspective,
            yaw_deg: dx.atan2(dy).to_degrees(),
            pitch_deg: dz.atan2(dx.hypot(dy)).to_degrees(),
            distance_m: dx.hypot(dy).hypot(dz),
            fov_y_deg: angle,
            ..Default::default()
        };
        cam.validate()?;
        Ok(cam)
    }
    pub fn shape(&self, z: f64) -> Result<Shape, String> {
        if !Layout::choices(self.tool).contains(&self.layout) {
            return Err("Forma incompatível com a ferramenta escolhida.".into());
        }
        let input = self.tool.input();
        let n = self.points.len();
        if n < input.count() || n > 512 || (!input.extendable() && n != input.count()) {
            return Err(format!(
                "{} requer {} pontos de referência.",
                self.tool.name(),
                input.count()
            ));
        }
        if self.id.trim().is_empty()
            || self.values.len() != self.tool.fields().len()
            || self
                .values
                .iter()
                .chain(self.points.iter().flatten())
                .any(|v| !v.is_finite() || v.abs() > 1e7)
            || !z.is_finite()
            || self.text.chars().count() > 240
            || self.text.chars().any(char::is_control)
        {
            return Err("Confira os parâmetros, o texto e as coordenadas do elemento.".into());
        }
        if !self.tool.initial_text().is_empty() && self.text.trim().is_empty() {
            return Err("Escreva o texto do elemento.".into());
        }
        if self
            .points
            .windows(2)
            .any(|p| crate::sketch::distance(p[0], p[1]) < 1e-6)
        {
            return Err("Marque um ponto diferente do anterior.".into());
        }
        if input == Input::Rect
            && (0..2).any(|i| (self.points[0][i] - self.points[1][i]).abs() < 1e-5)
        {
            return Err("Marque dois cantos opostos de um retângulo.".into());
        }
        if self.figure.is_some() != (self.tool == Tool::Figure) {
            return Err("Figura ausente ou associada ao tipo incorreto.".into());
        }
        let s = match self.tool {
            Tool::Figure => self
                .figure
                .as_ref()
                .ok_or("Selecione uma imagem.")?
                .shape(self)?,
            Tool::Building(t) => t.shape(self, z)?,
            Tool::Draft(t) => t.shape(self, z)?,
            Tool::Camera => {
                self.camera(z)?;
                let a = self.points[0];
                let b = self.points[1];
                let angle = (b[1] - a[1]).atan2(b[0] - a[0]);
                let span = crate::sketch::distance(a, b).min(1.5);
                let side = |d: f64| {
                    let theta = angle + d * self.values[2].to_radians() * 0.5;
                    [a[0] + span * theta.cos(), a[1] + span * theta.sin()]
                };
                let (u, v) = (side(-1.), side(1.));
                Shape {
                    lines: vec![[a, u], [a, v], [u, v], [a, b]],
                    labels: vec![([a[0], a[1] - 0.21], self.text.clone())],
                    ..Default::default()
                }
            }
        };
        if s.faces.iter().any(|p| p.len() < 3)
            || s.faces
                .iter()
                .flatten()
                .flatten()
                .chain(s.lines.iter().flatten().flatten())
                .chain(s.labels.iter().flat_map(|(pt, _)| pt))
                .any(|v| !v.is_finite() || v.abs() > 1e9)
            || (s.lines.is_empty() && s.labels.is_empty() && s.faces.is_empty())
        {
            return Err("Geometria inválida. Confira as medidas.".into());
        }
        Ok(s)
    }
}
