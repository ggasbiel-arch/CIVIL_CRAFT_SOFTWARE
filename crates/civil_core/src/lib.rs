//! Projeto 2 — núcleo paramétrico inicial (não contém um kernel B-Rep).
pub mod building;
pub mod circle;
pub mod components;
pub mod documentation;
pub mod drafting;
pub mod figure;
pub mod geometry;
pub mod history;
pub mod joinery;
pub mod kit;
pub mod masters;
pub mod navigation;
pub mod sketch;
pub mod technical;
pub mod wall_section;
pub mod walls;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub name: String,
    pub levels: Vec<Level>,
    #[serde(default)]
    pub buildings: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub level_buildings: std::collections::BTreeMap<String, String>,
    pub elements: Vec<Element>,
    #[serde(default)]
    pub information: navigation::ProjectInformation,
    #[serde(default)]
    pub workspace: navigation::Workspace,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub id: String,
    pub name: String,
    pub elevation_m: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Element {
    Wall(Wall),
    Part(kit::Part),
    Sketch(sketch::Sketch),
    Slab(Slab),
    Extrusion(geometry::Extrusion),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Wall {
    #[serde(default)]
    pub circle_center: Option<Box<[f64; 2]>>,
    #[serde(default)]
    pub clockwise: bool,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub show_intersected_stories: bool,
    #[serde(default)]
    pub join_order: i32,
    #[serde(default)]
    pub surface_rgb: Option<[u8; 3]>,

    #[serde(default)]
    pub section: wall_section::Section,
    #[serde(default)]
    pub curve_via: Option<[f64; 2]>,
    #[serde(default)]
    pub end_thickness: Option<f64>,
    #[serde(default)]
    pub polygon: Vec<[f64; 2]>,

    #[serde(default)]
    pub layers: Vec<walls::WallLayer>,
    #[serde(default)]
    pub axis: walls::ReferenceAxis,
    #[serde(default)]
    pub offset_m: f64,
    #[serde(default)]
    pub base_offset_m: f64,
    #[serde(default)]
    pub top_offset_m: f64,
    #[serde(default)]
    pub top_level_id: Option<String>,
    #[serde(default)]
    pub openings: Vec<walls::Opening>,
    #[serde(default)]
    pub caps_m: [f64; 2],
    pub id: String,
    pub level_id: String,
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub thickness_m: f64,
    pub height_m: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slab {
    pub id: String,
    pub level_id: String,
    pub polygon: Vec<[f64; 2]>,
    pub thickness_m: f64,
}

impl Element {
    pub fn id(&self) -> &str {
        match self {
            Self::Wall(w) => &w.id,
            Self::Part(p) => &p.id,
            Self::Sketch(s) => &s.id,
            Self::Slab(s) => &s.id,
            Self::Extrusion(s) => &s.id,
        }
    }
    pub fn level_id(&self) -> &str {
        match self {
            Self::Wall(w) => &w.level_id,
            Self::Part(p) => &p.level_id,
            Self::Sketch(s) => &s.level_id,
            Self::Slab(s) => &s.level_id,
            Self::Extrusion(s) => &s.level_id,
        }
    }
}

impl Wall {
    pub fn length_m(&self) -> f64 {
        self.circle().map_or_else(
            || crate::sketch::distance(self.start, self.end),
            |(_, r, _, sweep)| r * sweep.abs(),
        )
    }
}

impl Slab {
    pub fn area_m2(&self) -> f64 {
        let n = self.polygon.len();
        if n < 3 {
            return 0.0;
        }
        let mut twice_area = 0.0;
        for i in 0..n {
            let a = self.polygon[i];
            let b = self.polygon[(i + 1) % n];
            twice_area += a[0] * b[1] - b[0] * a[1];
        }
        twice_area.abs() * 0.5
    }
}

impl Default for Project {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: "Projeto sem título".into(),
            levels: vec![Level {
                id: "P0".into(),
                name: "Térreo".into(),
                elevation_m: 0.0,
            }],
            buildings: Default::default(),
            level_buildings: Default::default(),
            elements: vec![],
            information: navigation::ProjectInformation::default(),
            workspace: navigation::Workspace::new_project(&[Level {
                id: "P0".into(),
                name: "Térreo".into(),
                elevation_m: 0.0,
            }]),
        }
    }
}

impl Project {
    /// A view without a marker retains its last parameters so linked sheets
    /// still work. Undo can restore the marker and resume synchronization.
    pub fn refresh_markers(&mut self) {
        for v in &mut self.workspace.viewpoints {
            let Some(source) = &v.source else { continue };
            let Some(Element::Part(p)) = self.elements.iter().find(|e| e.id() == source) else {
                continue;
            };
            let Some(l) = self.levels.iter().find(|l| l.id == p.level_id) else {
                continue;
            };
            if let Ok(mut updated) = p.viewpoint(l.elevation_m) {
                updated.id.clone_from(&v.id);
                *v = updated;
            }
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SCHEMA_VERSION {
            return Err("Versão de projeto incompatível".into());
        }
        if self.name.trim().is_empty() {
            return Err("Nome do projeto não pode ser vazio".into());
        }
        let mut ids = HashSet::new();
        for level in &self.levels {
            if level.id.trim().is_empty()
                || level.name.trim().is_empty()
                || !level.elevation_m.is_finite()
            {
                return Err("Pavimento inválido".into());
            }
            if !ids.insert(level.id.as_str()) {
                return Err("ID de pavimento repetido".into());
            }
        }
        if self.levels.is_empty() {
            return Err("Projeto sem pavimentos".into());
        }
        if self
            .buildings
            .iter()
            .any(|(n, z)| n.trim().is_empty() || !z.is_finite())
            || self
                .level_buildings
                .iter()
                .any(|(l, b)| !ids.contains(l.as_str()) || !self.buildings.contains_key(b))
        {
            return Err("Referência de edificação inválida.".into());
        }
        ids.clear();
        for element in &self.elements {
            if !ids.insert(element.id()) {
                return Err(format!("ID repetido: {}", element.id()));
            }
            let level = self
                .levels
                .iter()
                .find(|level| level.id == element.level_id())
                .ok_or_else(|| format!("Pavimento não encontrado: {}", element.level_id()))?;
            match element {
                Element::Wall(w) => {
                    validate_wall(w)?;
                    w.validate_openings(self.wall_height(w)?)?;
                    w.validate_section(self.wall_height(w)?)?;
                }
                Element::Part(p) => {
                    p.shape(level.elevation_m)?;
                }
                Element::Sketch(s) => s.validate()?,
                Element::Slab(s) => validate_slab(s)?,
                Element::Extrusion(s) => s.validate(level.elevation_m)?,
            }
        }
        self.workspace.validate(&self.levels)?;
        Ok(())
    }
}

fn valid_xy(point: [f64; 2]) -> bool {
    point.iter().all(|coord| coord.is_finite())
}
fn validate_wall(wall: &Wall) -> Result<(), String> {
    wall.validate_layers()?;
    if wall.circle_center.is_some()
        && (wall.curve_via.is_some()
            || wall.end != wall.start
            || !wall.polygon.is_empty()
            || wall.end_thickness.is_some()
            || wall.circle().is_none())
    {
        return Err(
            "A parede circular exige centro e raio válidos e espessura constante ao longo do eixo."
                .into(),
        );
    }
    if wall.curve_via.is_some() && wall.circle().is_none() {
        return Err("Arco de parede inválido.".into());
    }
    if !wall.polygon.is_empty() {
        crate::sketch::triangles(&wall.polygon)?;
        if !wall.openings.is_empty()
            || !wall.layers.is_empty()
            || wall.curve_via.is_some()
            || wall.end_thickness.is_some()
        {
            return Err("Parede poligonal requer estrutura simples e contorno livre.".into());
        }
    }
    if wall
        .end_thickness
        .is_some_and(|v| !v.is_finite() || v <= 1e-7)
    {
        return Err("Espessura final inválida.".into());
    }
    if let Some((_, r, _, _)) = wall.circle()
        && r <= wall.offset_m.abs() + wall.thickness_m.max(wall.end_thickness.unwrap_or(0.))
    {
        return Err("Raio insuficiente para a espessura e deslocamento.".into());
    }

    if [wall.offset_m, wall.base_offset_m, wall.top_offset_m]
        .iter()
        .any(|v| !v.is_finite())
        || wall.id.trim().is_empty()
        || !valid_xy(wall.start)
        || !valid_xy(wall.end)
        || !wall.thickness_m.is_finite()
        || wall.thickness_m <= 0.0
        || !wall.height_m.is_finite()
        || wall.height_m <= 0.0
        || wall.length_m() < 0.01
    {
        return Err(format!("Parede inválida: {}", wall.id));
    }
    Ok(())
}
fn validate_slab(slab: &Slab) -> Result<(), String> {
    if slab.id.trim().is_empty()
        || slab.polygon.len() < 3
        || slab.polygon.iter().any(|p| !valid_xy(*p))
        || !slab.thickness_m.is_finite()
        || slab.thickness_m <= 0.0
        || slab.area_m2() < 0.0001
    {
        return Err(format!("Laje inválida: {}", slab.id));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_project_is_valid() {
        let project = Project::default();
        project.validate().unwrap();
        assert!(project.elements.is_empty());
    }

    #[test]
    fn empty_project_round_trip() {
        let project = Project::default();
        let json = serde_json::to_string(&project).unwrap();
        let restored: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(project, restored);
    }

    #[test]
    fn duplicate_level_id_is_rejected() {
        let mut project = Project::default();
        project.levels.push(project.levels[0].clone());
        assert!(project.validate().is_err());
    }

    #[test]
    fn legacy_elements_remain_readable() {
        let json = r#"{"schema_version":1,"name":"Legacy","levels":[{"id":"P0","name":"Ground","elevation_m":0.0}],"elements":[{"type":"wall","id":"W1","level_id":"P0","start":[0.0,0.0],"end":[2.0,0.0],"thickness_m":0.2,"height_m":2.8}]}"#;
        let project: Project = serde_json::from_str(json).unwrap();
        project.validate().unwrap();
    }
}
