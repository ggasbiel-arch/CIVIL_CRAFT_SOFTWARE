use super::*;
use crate::pull::{Motion, PullTool, unproject};
use civil_core::Element;
use civil_core::geometry::{Extrusion, PrismFace};
use civil_core::history::SolidHistory;

pub(super) struct Cad {
    pub(super) history: SolidHistory,
    selected: Option<String>,
    pub(super) picked: Option<String>,
    profile: String,
    height: f64,
    position: [f64; 3],
    pub(super) open: bool,
    wire: bool,
    pub(super) pull: Option<PullTool>,
}
impl Default for Cad {
    fn default() -> Self {
        Self {
            history: Default::default(),
            selected: None,
            picked: None,
            profile: "0 0\n4 0\n4 3\n0 3".into(),
            height: 2.7,
            position: [0.; 3],
            open: false,
            wire: false,
            pull: None,
        }
    }
}
impl Cad {
    pub(super) fn solid<'a>(&self, project: &'a Project) -> Option<&'a Extrusion> {
        project.elements.iter().find_map(|e| match e {
            Element::Extrusion(s) if Some(&s.id) == self.selected.as_ref() => Some(s),
            _ => None,
        })
    }
    pub(super) fn select(&mut self, project: &Project, id: Option<String>) {
        self.picked = id.clone();
        self.selected = id.filter(|id| {
            project
                .elements
                .iter()
                .any(|e| matches!(e,Element::Extrusion(s) if &s.id==id))
        });
        if let Some(s) = self.solid(project) {
            self.position = s.translation_m;
            self.height = s.height_m;
            self.profile = s
                .profile
                .iter()
                .map(|[x, y]| format!("{x} {y}"))
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    fn apply(&mut self, project: &mut Project, level: &str) -> Result<String, String> {
        let mut profile = Vec::new();
        for (i, line) in self
            .profile
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let mut words = line.split_whitespace();
            let mut number = || {
                words
                    .next()
                    .and_then(|v| v.replace(',', ".").parse::<f64>().ok())
            };
            match (number(), number(), words.next()) {
                (Some(x), Some(y), None) => profile.push([x, y]),
                _ => return Err(format!("Linha {}: informe duas coordenadas X Y.", i + 1)),
            }
        }
        // A user may explicitly repeat the first point to close the ring.
        if profile.len() > 1 && profile.first() == profile.last() {
            profile.pop();
        }
        self.store_profile(
            project,
            level,
            profile,
            self.position,
            self.height,
            self.selected.clone(),
        )
    }
    pub(super) fn store_profile(
        &mut self,
        project: &mut Project,
        level: &str,
        profile: Vec<[f64; 2]>,
        position: [f64; 3],
        height: f64,
        existing: Option<String>,
    ) -> Result<String, String> {
        let mut next_id = None;
        let mut solid = if let Some(id) = &existing {
            let s = project
                .elements
                .iter()
                .find_map(|e| match e {
                    Element::Extrusion(s) if &s.id == id => Some(s),
                    _ => None,
                })
                .ok_or("Sólido inexistente")?;
            s.clone()
        } else {
            let mut index = project.workspace.next_id;
            let id = loop {
                let id = format!("solid-{index}");
                if !project.elements.iter().any(|e| e.id() == id) {
                    next_id = Some(index.checked_add(1).ok_or("IDs esgotados")?);
                    break id;
                }
                index = index.checked_add(1).ok_or("IDs esgotados")?;
            };
            Extrusion {
                id,
                level_id: level.into(),
                profile: vec![],
                height_m: 0.,
                translation_m: [0.; 3],
                properties: Default::default(),
            }
        };
        solid.profile = profile;
        solid.height_m = height;
        solid.translation_m = position;
        let id = solid.id.clone();
        self.history
            .edit(project, existing.as_deref(), Some(solid))?;
        if let Some(next) = next_id {
            project.workspace.next_id = next;
        }
        self.select(project, Some(id.clone()));
        Ok(format!("Sólido {id} atualizado."))
    }
    fn delete(&mut self, project: &mut Project) -> Result<String, String> {
        let id = self.selected.as_deref().ok_or("Selecione um sólido")?;
        self.history.edit(project, Some(id), None)?;
        self.select(project, None);
        Ok("Sólido excluído.".into())
    }
    pub(super) fn step(&mut self, project: &mut Project, forward: bool) {
        if forward {
            self.history.redo(project)
        } else {
            self.history.undo(project)
        }
        let id = self.solid(project).map(|s| s.id.clone());
        self.select(project, id);
    }
    pub(super) fn panel(
        &mut self,
        ctx: &egui::Context,
        project: &mut Project,
        level: &str,
        status: &mut String,
    ) {
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Extrusão de perfil")
            .open(&mut open)
            .default_width(250.)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.selected.as_deref().unwrap_or("Novo sólido"));
                    if self.selected.is_some() && ui.button("Novo").clicked() {
                        self.select(project, None);
                        self.position = [0.; 3];
                    }
                });
                ui.label("Perfil convexo · um par X Y por linha (m)");
                ui.text_edit_multiline(&mut self.profile);
                ui.horizontal(|ui| {
                    ui.label("Altura (m)");
                    ui.add(egui::DragValue::new(&mut self.height).speed(0.05));
                });
                ui.label("Posição no pavimento (m)");
                ui.horizontal(|ui| {
                    for (label, value) in ["X ", "Y ", "Z "].into_iter().zip(&mut self.position) {
                        ui.add(egui::DragValue::new(value).speed(0.05).prefix(label));
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.selected.is_some() {
                            "Aplicar"
                        } else {
                            "Criar sólido"
                        })
                        .clicked()
                    {
                        *status = self.apply(project, level).unwrap_or_else(|e| e);
                    }
                    if ui
                        .add_enabled(self.selected.is_some(), egui::Button::new("Excluir"))
                        .clicked()
                    {
                        *status = self.delete(project).unwrap_or_else(|e| e);
                    }
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.history.can_undo(), egui::Button::new("Desfazer"))
                        .clicked()
                    {
                        self.step(project, false);
                    }
                    if ui
                        .add_enabled(self.history.can_redo(), egui::Button::new("Refazer"))
                        .clicked()
                    {
                        self.step(project, true);
                    }
                });
                ui.checkbox(&mut self.wire, "Aramado");
            });
        self.open = open;
    }
}

struct Face {
    face: PrismFace,
    points: Vec<Pos2>,
    depths: Vec<f64>,
    id: String,
    mean_depth: f64,
    shade: u8,
    boundary: Option<[bool; 3]>,
    fitting: bool,
    seams: Option<[usize; 2]>,
}

impl Face {
    // Interpolate depth at the cursor, including perspective foreshortening.
    fn depth_at(&self, pos: Pos2, ortho: bool) -> Option<f64> {
        let p = self.points[0];
        for i in 1..self.points.len() - 1 {
            let (a, b, c) = (self.points[i] - p, self.points[i + 1] - p, pos - p);
            let cross = |u: Vec2, v: Vec2| {
                f64::from(u.x) * f64::from(v.y) - f64::from(u.y) * f64::from(v.x)
            };
            let det = cross(a, b);
            if det.abs() < 1e-9 {
                continue;
            }
            let u = cross(c, b) / det;
            let v = cross(a, c) / det;
            let w = 1. - u - v;
            if u >= -1e-7 && v >= -1e-7 && w >= -1e-7 {
                let [d0, d1, d2] = [self.depths[0], self.depths[i], self.depths[i + 1]];
                return Some(if ortho {
                    w * d0 + u * d1 + v * d2
                } else {
                    1. / (w / d0 + u / d1 + v / d2)
                });
            }
        }
        None
    }
}

impl Cad {
    pub(super) fn draw_solids(
        &mut self,
        project: &mut Project,
        rect: Rect,
        painter: &egui::Painter,
        response: &egui::Response,
        orbit: bool,
        status: &mut String,
    ) {
        let camera = &project.workspace.camera;
        let (eye, forward, _, _) = camera.axes();
        let ctx = painter.ctx();
        let hover = response.hover_pos().filter(|_| response.hovered());
        let click = response.clicked_by(PointerButton::Primary) && !orbit;
        let mut finish = false;
        let keyboard = !ctx.egui_wants_keyboard_input();
        let escape = keyboard && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if let Some(t) = &mut self.pull {
            if escape {
                if t.motion.take().is_none() {
                    self.pull = None;
                }
                *status = "Operação cancelada.".into();
                ctx.request_repaint();
            } else if let Some(m) = &mut t.motion {
                if let Some(p) = hover {
                    m.read_pointer(camera, rect, p);
                }
                if keyboard {
                    ctx.input(|i| {
                        for e in &i.events {
                            match e {
                                egui::Event::Text(s) | egui::Event::Paste(s)
                                    if s.chars()
                                        .all(|c| c.is_ascii_digit() || ",.+-".contains(c))
                                        && m.typed.len() + s.len() <= 32 =>
                                {
                                    m.typed.push_str(s)
                                }
                                egui::Event::Key {
                                    key: egui::Key::Backspace,
                                    pressed: true,
                                    ..
                                } => {
                                    m.typed.pop();
                                }
                                _ => {}
                            }
                        }
                    });
                }
                finish = click || (keyboard && ctx.input(|i| i.key_pressed(egui::Key::Enter)));
            }
        }
        let motion = self.pull.as_ref().and_then(|t| t.motion.as_ref());
        let moved = motion.and_then(|m| m.sketch.as_ref().map(|s| m.moved_face(s)));
        let candidate = motion.filter(|m| m.sketch.is_none()).map(Motion::candidate);
        let preview = candidate.as_ref().and_then(|c| c.as_ref().ok());
        let draft = self.pull.as_ref().and_then(|t| t.draft.as_ref());
        let mut faces = Vec::new();
        let wall_parts = project
            .elements
            .iter()
            .filter_map(|e| {
                if let Element::Wall(w) = e
                    && matches!(w.section, civil_core::wall_section::Section::Vertical)
                {
                    Some(w.parts(project.wall_height(w).unwrap_or(w.height_m)))
                } else {
                    None
                }
            })
            .flatten()
            .collect::<Vec<_>>();
        for original in project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Extrusion(s) => Some(s),
                _ => None,
            })
            .chain(wall_parts.iter())
            .chain(draft)
        {
            let s = preview.filter(|s| s.id == original.id).unwrap_or(original);
            let Some(level) = project.levels.iter().find(|l| l.id == s.level_id) else {
                continue;
            };
            let mesh = s.mesh(level.elevation_m);
            for (i, indices) in mesh.faces.iter().enumerate() {
                if s.height_m == 0. && i != 1 {
                    continue;
                }
                let face = match i {
                    0 => PrismFace::Base,
                    1 => PrismFace::Top,
                    _ => PrismFace::Side(indices[0], indices[1]),
                };
                let mut points = Vec::new();
                let mut depths = Vec::new();
                for &k in indices {
                    let p = mesh.vertices[k];
                    let Some([x, y]) = camera.project(p, rect.width().into(), rect.height().into())
                    else {
                        break;
                    };
                    points.push(rect.min + egui::vec2(x as f32, y as f32));
                    depths.push((0..3).map(|j| (p[j] - eye[j]) * forward[j]).sum::<f64>());
                }
                if points.len() != indices.len() {
                    continue;
                }
                let area: f32 = (1..points.len() - 1)
                    .map(|j| {
                        let a = points[j] - points[0];
                        let b = points[j + 1] - points[0];
                        a.x * b.y - a.y * b.x
                    })
                    .sum();
                // A visible outward loop is counterclockwise on this screen. egui expects clockwise.
                if area.abs() < 1e-5 || (!self.wire && s.height_m > 0. && area > 0.) {
                    continue;
                }
                if area < 0. {
                    points.reverse();
                    depths.reverse();
                }
                let mean_depth = depths.iter().sum::<f64>() / depths.len() as f64;
                let shade = if i == 1 {
                    185
                } else if i == 0 {
                    95
                } else {
                    let a = mesh.vertices[indices[0]];
                    let b = mesh.vertices[indices[1]];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    (135. + 30. * (dy - 0.4 * dx) / dx.hypot(dy)) as u8
                };
                faces.push(Face {
                    face,
                    points,
                    depths,
                    mean_depth,
                    id: s.id.clone(),
                    shade,
                    boundary: None,
                    fitting: false,
                    seams: None,
                });
            }
        }
        for e in &project.elements {
            let z = project.level_elevation(e.level_id());
            let mut outline = std::collections::HashSet::new();
            let fitting = matches!(e,Element::Wall(w) if matches!(w.section,civil_core::wall_section::Section::Vertical));
            let mut seams = std::collections::BTreeMap::new();
            let surfaces = match e {
                Element::Part(p) => {
                    let shape = p.shape(z).unwrap_or_default();
                    seams = shape.seams;
                    shape
                        .faces
                        .into_iter()
                        .map(|poly| (PrismFace::Top, poly))
                        .collect()
                }
                Element::Wall(w) if fitting => w
                    .fitting_shape_at(z, project.wall_height(w).unwrap_or(w.height_m))
                    .faces
                    .into_iter()
                    .map(|poly| (PrismFace::Top, poly))
                    .collect(),
                Element::Sketch(original) => {
                    let sketch = moved
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .filter(|s| s.id == original.id)
                        .unwrap_or(original);
                    // Retain only the perimeter when a cap is tessellated for picking.
                    for [a, b] in sketch.edges(z) {
                        outline.insert((a.map(f64::to_bits), b.map(f64::to_bits)));
                    }
                    sketch.surfaces(z)
                }
                Element::Wall(w)
                    if !matches!(w.section, civil_core::wall_section::Section::Vertical) =>
                {
                    w.surfaces(project.wall_height(w).unwrap_or(w.height_m), z)
                        .into_iter()
                        .map(|p| (PrismFace::Top, p))
                        .collect()
                }
                _ => continue,
            };
            for (index, (face, world)) in surfaces.into_iter().enumerate() {
                let mut points = vec![];
                let mut depths = vec![];
                for p in &world {
                    let Some([x, y]) =
                        camera.project(*p, rect.width().into(), rect.height().into())
                    else {
                        break;
                    };
                    points.push(rect.min + egui::vec2(x as f32, y as f32));
                    depths.push((0..3).map(|i| (p[i] - eye[i]) * forward[i]).sum::<f64>());
                }
                if points.len() != world.len() {
                    continue;
                }
                let a = points[1] - points[0];
                let b = points[2] - points[0];
                let area = a.x * b.y - a.y * b.x;
                if area.abs() < 1e-5 {
                    continue;
                }
                // Deck faces are outward wound. Do not project the underside
                // over the visible skin when sorting the strips around a hole.
                if !seams.is_empty() && !self.wire && area > 0. {
                    continue;
                }
                if area < 0. && seams.is_empty() {
                    points.reverse();
                    depths.reverse();
                }
                let boundary = if world.len() == 3 && !outline.is_empty() {
                    let mut corners = [world[0], world[1], world[2]];
                    if area < 0. {
                        corners.reverse();
                    }
                    Some(std::array::from_fn(|i| {
                        let a = corners[i].map(f64::to_bits);
                        let b = corners[(i + 1) % 3].map(f64::to_bits);
                        outline.contains(&(a, b)) || outline.contains(&(b, a))
                    }))
                } else {
                    None
                };
                let shade = if matches!(e, Element::Part(_)) || fitting {
                    let a = world[0];
                    let u = world[1];
                    let v = world[2];
                    let [x, y, z] = std::array::from_fn(|i| u[i] - a[i]);
                    let [i, j, k] = std::array::from_fn(|i| v[i] - a[i]);
                    let (nx, ny, nz) = (y * k - z * j, z * i - x * k, x * j - y * i);
                    (115.
                        + 70. * (0.38 * nx - 0.46 * ny + 0.8 * nz).abs()
                            / nx.hypot(ny).hypot(nz).max(1e-12)) as u8
                } else if matches!(face, PrismFace::Side(..)) {
                    141
                } else {
                    178
                };
                faces.push(Face {
                    fitting,
                    seams: seams.get(&index).copied(),
                    boundary,
                    id: e.id().to_owned(),
                    face,
                    shade,
                    mean_depth: depths.iter().sum::<f64>() / depths.len() as f64,
                    points,
                    depths,
                });
            }
        }
        faces.sort_by(|a, b| b.mean_depth.total_cmp(&a.mean_depth));
        let hit = hover.and_then(|p| {
            faces
                .iter()
                .filter_map(|f| {
                    Some((
                        f.depth_at(p, camera.projection == ProjectionMode::Orthographic)?,
                        f,
                    ))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|(_, f)| draft.is_none_or(|s| s.id == f.id))
                .map(|(d, f)| (f.id.clone(), f.face, unproject(camera, rect, p, d)))
        });
        let eligible = |id: &str, face: PrismFace| {
            draft.is_some_and(|s| s.id == id)
                || project.elements.iter().any(|e| match e {
                    Element::Extrusion(s) => s.id == id,
                    Element::Sketch(s) => {
                        s.id == id
                            && s.kind == civil_core::sketch::Kind::Face
                            && !matches!(face, PrismFace::Side(..))
                    }
                    _ => false,
                })
        };
        let hover_face = hit
            .as_ref()
            .filter(|(id, face, _)| eligible(id, *face))
            .map(|(id, face, _)| (id, *face));
        let active_face = motion.map(|m| {
            (
                &m.source.id,
                if m.source.height_m == 0. && m.measure().unwrap_or(0.) < 0. {
                    PrismFace::Base
                } else {
                    m.face
                },
            )
        });
        let wall_colors: std::collections::HashMap<_, _> = project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Part(p) => Some((
                    p.id.as_str(),
                    p.color.unwrap_or_else(|| crate::toolbox::tone(p.tool)),
                )),
                Element::Wall(w) => w.surface_rgb.map(|rgb| (w.id.as_str(), rgb)),
                _ => None,
            })
            .collect();
        let parts: std::collections::HashSet<_> = project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Part(p) => Some(p.id.as_str()),
                _ => None,
            })
            .collect();
        let zones: std::collections::HashSet<_> = project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Part(p)
                    if p.tool
                        == civil_core::kit::Tool::Building(
                            civil_core::building::BuildingTool::Zone,
                        ) =>
                {
                    Some(p.id.as_str())
                }
                _ => None,
            })
            .collect();
        for f in faces {
            let highlighted =
                self.pull.is_some() && active_face.or(hover_face) == Some((&f.id, f.face));
            let selected = self.picked.as_ref() == Some(&f.id);
            let stroke = Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    Color32::GOLD
                } else {
                    Color32::from_gray(75)
                },
            );
            let fill = if highlighted {
                Color32::from_rgb(71, 181, 171)
            } else if self.wire {
                Color32::TRANSPARENT
            } else {
                if f.fitting {
                    let b = f.shade;
                    Color32::from_rgb(b.saturating_add(30), b, b.saturating_sub(30))
                } else if let Some(rgb) = wall_colors.get(f.id.as_str()) {
                    let [r, g, b] =
                        rgb.map(|c| (u16::from(c) * u16::from(f.shade) / 185).min(255) as u8);
                    Color32::from_rgb(r, g, b)
                } else {
                    Color32::from_rgb(f.shade - 35, f.shade - 5, f.shade)
                }
            };
            let fill = if zones.contains(f.id.as_str()) && !self.wire {
                fill.gamma_multiply(0.24)
            } else {
                fill
            };
            if let Some(boundary) = f.boundary {
                let corners = [f.points[0], f.points[1], f.points[2]];
                painter.add(egui::Shape::convex_polygon(
                    f.points,
                    fill,
                    Stroke::new(1., fill),
                ));
                for (i, visible) in boundary.into_iter().enumerate() {
                    if visible {
                        painter.line_segment([corners[i], corners[(i + 1) % 3]], stroke);
                    }
                }
            } else if f.fitting || parts.contains(f.id.as_str()) {
                crate::toolbox::paint_face(painter, &f.points, fill, stroke, f.seams);
            } else {
                painter.add(egui::Shape::convex_polygon(f.points, fill, stroke));
            }
        }
        if let Some(m) = motion {
            let value = if m.typed.is_empty() {
                let d = if m.distance.abs() < 0.0005 {
                    0.
                } else {
                    m.distance
                };
                format!("{d:.3}").replace('.', ",")
            } else {
                m.typed.clone()
            };
            let hint = match &candidate {
                Some(Err(e)) if !m.typed.is_empty() || m.distance.abs() > 1e-6 => e.as_str(),
                _ => "Clique ou pressione Enter para confirmar · Esc cancela",
            };
            painter.text(
                rect.left_top() + egui::vec2(16., 45.),
                egui::Align2::LEFT_TOP,
                format!("Distância   {value} m   ·   {hint}"),
                egui::FontId::proportional(16.),
                Color32::WHITE,
            );
        }
        if finish && let Some(result) = moved {
            match result {
                Ok(s) => {
                    let id = s.id.clone();
                    let element = if s.plane == civil_core::sketch::Plane::XY {
                        let prism = Extrusion {
                            id: id.clone(),
                            profile: s.points.clone(),
                            level_id: s.level_id.clone(),
                            translation_m: [0., 0., s.offset + s.depth.min(0.)],
                            height_m: s.depth.abs(),
                            properties: Default::default(),
                        };
                        if prism.validate(project.level_elevation(&s.level_id)).is_ok() {
                            Element::Extrusion(prism)
                        } else {
                            Element::Sketch(s)
                        }
                    } else {
                        Element::Sketch(s)
                    };
                    match self.history.edit_element(project, Some(&id), Some(element)) {
                        Ok(()) => {
                            self.select(project, Some(id));
                            self.pull = Some(Default::default());
                            *status = "Extrusão da face confirmada.".into();
                        }
                        Err(e) => *status = e,
                    }
                }
                Err(e) => *status = e,
            }
            ctx.request_repaint();
        } else if finish {
            let Some(result) = candidate else { return };
            match result {
                Ok(s) => {
                    let existing = if draft.is_some() {
                        None
                    } else {
                        Some(s.id.clone())
                    };
                    match self.store_profile(
                        project,
                        &s.level_id,
                        s.profile,
                        s.translation_m,
                        s.height_m,
                        existing,
                    ) {
                        Ok(msg) => {
                            *status = msg;
                            self.pull = Some(PullTool::default());
                        }
                        Err(e) => *status = e,
                    }
                }
                Err(e) => *status = e,
            }
            ctx.request_repaint();
        } else if click && !escape && motion.is_none() {
            if let Some(tool) = &mut self.pull {
                if let Some((id, face, anchor)) = hit {
                    if project
                        .elements
                        .iter()
                        .any(|e| matches!(e,Element::Wall(w) if w.id==id))
                    {
                        *status="Para mudar a altura desta parede, escolha Selecionar e clique em Editar parede.".into();
                        return;
                    }
                    if project
                        .elements
                        .iter()
                        .any(|e| matches!(e,Element::Part(p) if p.id==id))
                    {
                        *status =
                            "Escolha Selecionar e Editar elemento para ajustar as medidas.".into();
                        return;
                    }
                    // A pending profile must be finished or cancelled before editing a different solid.
                    if tool.draft.is_none()
                        && let Some(s) = project.elements.iter().find_map(|e| match e {
                            Element::Sketch(s) if s.id == id => Some(s),
                            _ => None,
                        })
                    {
                        if matches!(face, PrismFace::Side(..)) {
                            *status = "Selecione uma das duas faces do perfil.".into();
                            return;
                        }
                        if let Ok(m) = Motion::start_face(
                            s,
                            face,
                            project.level_elevation(&s.level_id),
                            anchor,
                        ) {
                            tool.motion = Some(m);
                            *status = "Mova o mouse ou digite a distância.".into();
                        }
                        ctx.request_repaint();
                        return;
                    }
                    let solid = if let Some(d) = &tool.draft {
                        Some(d).filter(|s| s.id == id)
                    } else {
                        project.elements.iter().find_map(|e| match e {
                            Element::Extrusion(s) if s.id == id => Some(s),
                            _ => None,
                        })
                    };
                    if let Some(s) = solid
                        && let Some(level) = project.levels.iter().find(|l| l.id == s.level_id)
                    {
                        match Motion::start(s, face, level.elevation_m, anchor) {
                            Ok(m) => {
                                tool.motion = Some(m);
                                *status = "Mova o mouse ou digite a distância em metros.".into();
                            }
                            Err(e) => *status = e,
                        }
                    }
                }
            } else {
                self.select(project, hit.map(|h| h.0));
                if self.picked.is_some() {
                    *status = "Elemento selecionado.".into();
                }
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use egui::{Event, Modifiers, RawInput};

    pub(crate) fn frame(
        ctx: &egui::Context,
        app: &mut StudioApp,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |root| {
            app.top_bar(root);
            app.navigator(root);
            egui::CentralPanel::default().show(root, |ui| {
                app.canvas_header(ui);
                if app.preview_sheet {
                    app.draw_sheet_preview(ui);
                } else {
                    app.draw_viewport(ui);
                }
            });
            app.toolbox_windows(ctx);
            app.cad
                .panel(ctx, &mut app.project, &app.active_level, &mut app.status);
        });
        // Headless frames inspect shapes; there is no GPU texture consumer.
        output.textures_delta.clear();
        output
    }
    pub(crate) fn click(ctx: &egui::Context, app: &mut StudioApp, pos: Pos2) {
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }
    pub(crate) fn button(ctx: &egui::Context, app: &mut StudioApp, label: &str) {
        frame(ctx, app, vec![]);
        let output = frame(ctx, app, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Controle ausente: {label}"));
        click(ctx, app, pos);
    }
    #[test]
    fn desktop_create_pick_edit_save_reopen_delete_and_undo() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Perfil por coordenadas");
        button(&ctx, &mut app, "Criar sólido");
        assert_eq!(app.project.elements.len(), 1, "{}", app.status);
        let id = app.cad.selected.clone().unwrap();
        // Hide the floating editor and click the model through the normal viewport response.
        app.cad.open = false;
        app.cad.select(&app.project, None);
        frame(&ctx, &mut app, vec![]);
        let output = frame(&ctx, &mut app, vec![]);
        let face = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Path(p) if p.closed && p.fill == Color32::from_rgb(150, 180, 185) => {
                    let center = p.points.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2())
                        / p.points.len() as f32;
                    Some(center.to_pos2())
                }
                _ => None,
            })
            .expect("Face superior visível");
        click(&ctx, &mut app, face);
        assert_eq!(app.cad.selected.as_ref(), Some(&id));
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Perfil por coordenadas");
        app.cad.position = [1.25, 0., 2.];
        button(&ctx, &mut app, "Aplicar");
        assert_eq!(
            app.cad.solid(&app.project).unwrap().translation_m,
            [1.25, 0., 2.]
        );
        let file =
            std::env::temp_dir().join(format!("civil-e4-ui-{}.bim.json", std::process::id()));
        app.file_path = file.to_str().unwrap().into();
        app.save_project();
        app.new_project();
        app.open_from(&file);
        std::fs::remove_file(file).unwrap();
        assert!(!app.cad.history.can_undo());
        app.cad.select(&app.project, Some(id));
        assert_eq!(app.cad.position, [1.25, 0., 2.]);
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Perfil por coordenadas");
        button(&ctx, &mut app, "Excluir");
        assert!(app.project.elements.is_empty());
        button(&ctx, &mut app, "Desfazer");
        assert_eq!(app.project.elements.len(), 1);
        button(&ctx, &mut app, "Refazer");
        assert!(app.project.elements.is_empty());
    }
}
