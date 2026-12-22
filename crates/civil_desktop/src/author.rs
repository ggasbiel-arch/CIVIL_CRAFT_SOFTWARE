use super::*;
#[path = "placement.rs"]
mod placement;
use crate::plan::PlanView;
use crate::toolbox::Action;
use civil_core::circle::{Circle, Constraint, tangent_circles};
use civil_core::kit::{Input, Part};
use civil_core::{
    Element, Wall,
    sketch::{self, Kind, Plane, Sketch},
};
#[derive(Clone, Copy, PartialEq)]
enum Construction {
    Three,
    Circumference,
    Center,
    Tangent,
}
type Point = [f64; 2];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Kit(Action),
    Line,
    Arc,
    Face,
    Rect,
    Wall,
    WallChain,
    WallRect,
    WallArc,
    WallPolygon,
    Select,
}
impl Mode {
    fn label(self) -> &'static str {
        match self {
            Self::Kit(a) => a.name(),
            Self::Line => "Linha",
            Self::Arc => "Arco",
            Self::Face => "Face",
            Self::Rect => "Retângulo livre",
            Self::Wall => "Parede reta",
            Self::WallChain => "Paredes em cadeia",
            Self::WallArc => "Parede curva",
            Self::WallPolygon => "Parede poligonal",
            Self::WallRect => "Recinto",
            Self::Select => "Selecionar",
        }
    }
    pub(super) fn wall(self) -> bool {
        matches!(
            self,
            Self::Wall | Self::WallChain | Self::WallRect | Self::WallArc | Self::WallPolygon
        )
    }
}
pub(super) struct Author {
    mode: Mode,
    construction: Construction,
    full: bool,
    clockwise: bool,
    constraints: Vec<Constraint>,
    next_constraint: Option<Constraint>,
    solutions: Vec<Circle>,
    plane: Plane,
    offset: f64,
    level: String,
    view: String,
    points: Vec<Point>,
    camera: PlanView,
    fit: bool,
    coordinate: String,
    thickness: f64,
    height: f64,
    selection: Option<String>,
    group: Vec<String>,
    prototype: Option<Part>,
}
fn wall_choice(ui: &mut egui::Ui, mode: Mode, selected: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(egui::vec2(206., 35.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, selected, mode.label())
    });
    let p = ui.painter();
    let color = Color32::from_rgb(20, 81, 78);
    if response.hovered() || selected || response.has_focus() {
        p.rect_filled(r, 5., ui.visuals().selection.bg_fill);
    }
    let at = |x, y| r.left_center() + egui::vec2(x, y);
    let points = match mode {
        Mode::Wall => vec![at(9., 7.), at(36., -7.)],
        Mode::WallChain => vec![at(9., 7.), at(9., -7.), at(25., -7.), at(35., 4.)],
        Mode::WallRect => vec![
            at(9., 7.),
            at(9., -7.),
            at(36., -7.),
            at(36., 7.),
            at(9., 7.),
        ],
        Mode::WallArc => (0..=20)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / 20.;
                at(22. + 13. * a.cos(), 7. - 15. * a.sin())
            })
            .collect(),
        _ => vec![
            at(9., 7.),
            at(14., -7.),
            at(26., -7.),
            at(36., 4.),
            at(9., 7.),
        ],
    };
    p.add(egui::Shape::line(points, Stroke::new(3., color)));
    p.text(
        at(48., 0.),
        egui::Align2::LEFT_CENTER,
        mode.label(),
        egui::FontId::proportional(14.),
        color,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn rect_points(a: Point, b: Point) -> Vec<Point> {
    vec![a, [b[0], a[1]], b, [a[0], b[1]]]
}
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let t =
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-16)).clamp(0., 1.);
    sketch::distance(p, [a[0] + t * dx, a[1] + t * dy])
}
impl Author {
    pub(super) fn frame_drawing(&mut self) {
        self.fit = true;
    }

    pub(super) fn mode(&self) -> Mode {
        self.mode
    }

    pub(super) fn reset_after_history(&mut self) {
        self.group.clear();
        self.clear_points();
        self.selection = None;
    }

    fn change_tool(&mut self, mode: Mode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.group.clear();
        self.prototype = None;
        self.clear_points();
        self.coordinate.clear();
        if mode == Mode::Arc && self.construction == Construction::Tangent {
            self.construction = Construction::Three;
        }
        if mode.wall() && self.plane != Plane::XY {
            self.plane = Plane::XY;
            self.fit = true;
            self.selection = None;
        }
    }

    fn next_gesture(&self) -> &'static str {
        let n = self.points.len();
        match self.mode {
            Mode::Kit(_)
                if self.prototype.as_ref().is_some_and(|p| {
                    p.layout != civil_core::kit::Layout::Standard
                        && p.tool
                            == civil_core::kit::Tool::Building(
                                civil_core::building::BuildingTool::Stair,
                            )
                }) =>
            {
                if n == 0 {
                    "Marque o início da subida."
                } else {
                    "Marque o fim do primeiro lance, antes do patamar."
                }
            }
            Mode::Kit(a) => a.hint(n),
            Mode::Select => "Clique em um elemento para selecioná-lo.",
            Mode::Rect | Mode::WallRect if n == 0 => "Clique no primeiro canto.",
            Mode::Rect | Mode::WallRect => "Clique no canto oposto.",
            Mode::Arc | Mode::WallArc => match self.construction {
                Construction::Tangent if !self.solutions.is_empty() => {
                    "Clique no círculo desejado."
                }
                Construction::Tangent => match self.constraints.len() {
                    0 => "Clique na primeira borda ou ponto de tangência.",
                    1 => "Clique na segunda borda ou ponto de tangência.",
                    _ => "Clique na terceira borda ou ponto de tangência.",
                },
                Construction::Center if n == 0 => "Clique no centro.",
                Construction::Center if n == 1 => "Clique para definir o raio.",
                Construction::Circumference if n < 3 => [
                    "Clique no início da circunferência.",
                    "Marque outro ponto da circunferência.",
                    "Marque o terceiro ponto.",
                ][n],
                Construction::Three if n == 0 => "Clique no início do arco.",
                Construction::Three if n == 1 => "Clique onde o arco deve passar.",
                _ => "Clique para definir o fim do arco.",
            },
            Mode::Wall | Mode::WallChain if n == 0 => "Clique onde a parede começa.",
            Mode::Wall | Mode::WallChain => "Clique onde a parede termina.",
            _ if n == 0 => "Clique no primeiro ponto.",
            Mode::WallPolygon | Mode::Face | Mode::Line if n >= 3 => {
                "Clique no próximo ponto ou feche o contorno."
            }
            _ => "Clique no próximo ponto.",
        }
    }

    fn make(&self, id: String, kind: Kind, points: Vec<Point>) -> Element {
        Element::Sketch(Sketch {
            id,
            level_id: self.level.clone(),
            depth: 0.,
            kind,
            points,
            plane: self.plane,
            offset: self.offset,
        })
    }
    fn add(&mut self, app: &mut StudioApp, p: Point) -> Result<(), String> {
        if let Mode::Kit(a) = self.mode {
            return self.place(app, a, p);
        }
        if matches!(self.mode, Mode::Arc | Mode::WallArc)
            && self.construction != Construction::Three
        {
            return self.curve_input(app, p);
        }
        if self.points.is_empty() {
            self.points.push(p);
            return Ok(());
        }
        let first = self.points[0];
        let last = *self.points.last().unwrap();
        if sketch::distance(p, last) < 1e-7 {
            return Err("Escolha outro ponto.".into());
        }
        let mut items = vec![];
        let mut next = app.project.workspace.next_id;
        let mut id = || loop {
            let value = format!("modelo-{next}");
            next = next.checked_add(1).ok_or("IDs esgotados")?;
            if !app.project.elements.iter().any(|e| e.id() == value) {
                break Ok::<String, String>(value);
            }
        };
        let keep = match self.mode {
            Mode::Arc if self.points.len() == 1 => {
                self.points.push(p);
                return Ok(());
            }
            Mode::Arc => {
                items.push(self.make(id()?, Kind::Arc, vec![first, last, p]));
                false
            }
            Mode::Rect => {
                items.push(self.make(id()?, Kind::Face, rect_points(first, p)));
                false
            }
            Mode::Face if p != first => {
                if self.points.len() >= 512 {
                    return Err("Limite de 512 vértices por face.".into());
                }
                self.points.push(p);
                return Ok(());
            }
            Mode::Face => {
                items.push(self.make(id()?, Kind::Face, self.points.clone()));
                false
            }
            Mode::Line => {
                items.push(self.make(id()?, Kind::Line, vec![last, p]));
                if p == first && self.points.len() >= 3 {
                    items.push(self.make(id()?, Kind::Face, self.points.clone()));
                    false
                } else {
                    true
                }
            }
            Mode::WallArc if self.points.len() == 1 => {
                self.points.push(p);
                return Ok(());
            }
            Mode::WallPolygon if p != first => {
                if self.points.len() >= 512 {
                    return Err("Limite de vértices.".into());
                }
                self.points.push(p);
                return Ok(());
            }
            Mode::WallArc | Mode::WallPolygon => {
                let poly = self.mode == Mode::WallPolygon;
                items.push(Element::Wall(Wall {
                    id: id()?,
                    level_id: self.level.clone(),
                    start: first,
                    end: if poly { self.points[1] } else { p },
                    curve_via: (!poly).then_some(last),
                    polygon: if poly { self.points.clone() } else { vec![] },
                    height_m: self.height,
                    thickness_m: self.thickness,
                    base_offset_m: self.offset,
                    ..Default::default()
                }));
                false
            }
            mode if mode.wall() => {
                let path = if mode == Mode::WallRect {
                    let mut pts = rect_points(first, p);
                    pts.push(first);
                    pts
                } else {
                    vec![last, p]
                };
                for pair in path.windows(2) {
                    items.push(Element::Wall(Wall {
                        id: id()?,
                        level_id: self.level.clone(),
                        start: pair[0],
                        end: pair[1],
                        height_m: self.height,
                        thickness_m: self.thickness,
                        base_offset_m: self.offset,
                        ..Default::default()
                    }));
                }
                mode == Mode::WallChain && p != first
            }
            _ => return Ok(()),
        };
        let mut replacement = None;
        if self.mode == Mode::Line {
            for e in &app.project.elements {
                if let Element::Sketch(face) = e
                    && face.level_id == self.level
                    && face.plane == self.plane
                    && (face.offset - self.offset).abs() < 1e-7
                    && let Some([one, two]) = face.split_chord(last, p)
                {
                    let mut original = face.clone();
                    original.points = one;
                    replacement = Some(Element::Sketch(original));
                    items.push(self.make(id()?, Kind::Face, two));
                    break;
                }
            }
        }
        if items.len() == 1
            && let Element::Sketch(s) = &items[0]
            && s.kind != Kind::Face
            && let Some(boundary) = s.close_with(app.project.elements.iter().filter_map(|e| {
                if let Element::Sketch(s) = e {
                    Some(s)
                } else {
                    None
                }
            }))
        {
            items.push(self.make(id()?, Kind::Face, boundary));
        }
        let selected = items.last().map(|e| e.id().to_owned());
        app.cad
            .history
            .replace_and_insert(&mut app.project, replacement, items)?;
        app.project.workspace.next_id = next;
        self.selection = selected;
        app.status = match self.mode {
            Mode::WallRect => "Recinto criado. Clique em Modelo 3D para conferir as paredes.",
            mode if mode.wall() => {
                "Parede criada. Use Editar parede para mudar as medidas ou inserir um vão."
            }
            Mode::Rect | Mode::Face => "Face criada. Clique em Puxar para dar volume.",
            Mode::Arc => "Arco criado.",
            _ => "Linha criada. Pressione Esc para encerrar a sequência.",
        }
        .into();
        if keep {
            self.points.push(p);
        } else {
            self.clear_points();
        }
        Ok(())
    }
    fn draw(&mut self, app: &mut StudioApp, ui: &mut egui::Ui) -> bool {
        let mut close = false;
        let mut pull = None;
        let mut view_to_open = None;
        ui.horizontal_wrapped(|ui| {
            ui.set_min_height(27.);
            ui.strong(self.mode.label());
            ui.separator();
            ui.label(self.next_gesture());
            if let Mode::Kit(a) = self.mode {
                let input = a.input();
                if let Some(p) = &mut self.prototype {
                    if !p.tool.initial_text().is_empty() {
                        ui.add(
                            egui::TextEdit::singleline(&mut p.text)
                                .desired_width(122.)
                                .char_limit(240)
                                .hint_text("Texto"),
                        );
                    }
                    crate::toolbox::layout_button(ui, p);
                    if !p.tool.fields().is_empty() {
                        ui.menu_button("Configurar", |ui| {
                            crate::toolbox::fields(ui, p);
                        });
                    }
                }
                if a == Action::Marquee && !self.group.is_empty() {
                    ui.strong(format!("{} selecionados", self.group.len()));
                    if ui.button("Excluir seleção").clicked() {
                        match app.cad.history.change_group(
                            &mut app.project,
                            self.group.iter().map(|id| (id.clone(), None)).collect(),
                        ) {
                            Ok(()) => {
                                self.group.clear();
                                app.status = "Seleção excluída. Ctrl+Z restaura o grupo.".into();
                            }
                            Err(e) => app.status = e,
                        }
                    }
                }
                if self.prototype.is_some()
                    && input.extendable()
                    && self.points.len() >= input.count()
                {
                    let accept = ui
                        .button(if input == Input::Polygon {
                            "Fechar contorno"
                        } else {
                            "Concluir"
                        })
                        .on_hover_text("Enter")
                        .clicked()
                        || (!ui.ctx().egui_wants_keyboard_input()
                            && !egui::Popup::is_any_open(ui.ctx())
                            && self.coordinate.is_empty()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if accept && let Err(e) = self.finish(app) {
                        app.status = e;
                    }
                }
            }
            if self.points.len() >= 3
                && matches!(self.mode, Mode::Face | Mode::Line | Mode::WallPolygon)
                && ui.button("Fechar contorno").clicked()
                && let Err(error) = self.add(app, self.points[0])
            {
                app.status = error;
            }
            if !self.points.is_empty() || !self.constraints.is_empty() {
                let label = if matches!(self.mode, Mode::Line | Mode::WallChain) {
                    "Terminar sequência"
                } else {
                    "Cancelar traçado"
                };
                if ui.button(label).on_hover_text("Esc").clicked() {
                    self.clear_points();
                }
            }
            if self.mode.wall() {
                ui.menu_button("Forma da parede", |ui| {
                    for mode in [
                        Mode::Wall,
                        Mode::WallChain,
                        Mode::WallRect,
                        Mode::WallArc,
                        Mode::WallPolygon,
                    ] {
                        if wall_choice(ui, mode, self.mode == mode) {
                            self.change_tool(mode);
                            ui.close();
                        }
                    }
                });
            }
            let sel = self
                .selection
                .as_ref()
                .and_then(|id| app.project.elements.iter().find(|e| e.id() == id));
            if let Some(e) = sel {
                ui.separator();
                ui.strong(match e {
                    Element::Part(p) => p.tool.name(),
                    Element::Wall(_) => "Parede selecionada",
                    Element::Sketch(s) if s.kind == Kind::Face => "Face selecionada",
                    Element::Sketch(s) if s.kind == Kind::Arc => "Arco selecionado",
                    Element::Sketch(_) => "Linha selecionada",
                    _ => "Elemento selecionado",
                });
                match e {
                    Element::Part(p) => {
                        if ui.button("Editar elemento").clicked() {
                            app.toolbox.edit = Some(p.clone());
                        }
                        if placement::is_view(p) && ui.button("Abrir vista").clicked() {
                            view_to_open = Some(p.clone());
                        }
                    }
                    Element::Wall(w) => {
                        if ui.button("Editar parede").clicked() {
                            app.wall_editor = Some(w.clone());
                        }
                    }
                    Element::Sketch(s)
                        if s.kind == Kind::Face && ui.button("Puxar face em 3D").clicked() =>
                    {
                        pull = Some(s.clone());
                    }
                    _ => {}
                }
            }
            if self.mode == Mode::Select
                && let Some(id) = self.selection.clone()
                && ui
                    .button("Excluir")
                    .on_hover_text("Excluir o elemento selecionado")
                    .clicked()
            {
                match app
                    .cad
                    .history
                    .edit_element(&mut app.project, Some(&id), None)
                {
                    Ok(()) => self.selection = None,
                    Err(e) => app.status = e,
                }
            }
        });
        if let Some(p) = view_to_open {
            if let Err(err) = placement::open_marker(app, &p) {
                app.status = err;
            } else {
                return true;
            }
        }
        if matches!(self.mode, Mode::Arc | Mode::WallArc) {
            ui.horizontal_wrapped(|ui| {
                ui.label("Construção");
                for (c, label) in [
                    (Construction::Three, "Três pontos"),
                    (Construction::Center, "Centro e raio"),
                    (Construction::Circumference, "Circunferência e fim"),
                    (Construction::Tangent, "Tangências"),
                ] {
                    if c == Construction::Tangent && self.mode != Mode::WallArc {
                        continue;
                    }
                    if ui
                        .selectable_value(&mut self.construction, c, label)
                        .changed()
                    {
                        self.clear_points();
                    }
                }
                if matches!(
                    self.construction,
                    Construction::Center | Construction::Circumference
                ) {
                    ui.checkbox(&mut self.clockwise, "Horário");
                    if self.mode == Mode::WallArc
                        && ui.checkbox(&mut self.full, "Círculo completo").changed()
                    {
                        self.clear_points();
                    }
                }
            });
        }
        if self.mode != Mode::Select || self.plane != Plane::XY || self.offset != 0. {
            ui.collapsing("Medidas e plano de desenho", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if !self.mode.wall() && !matches!(self.mode, Mode::Kit(_)) {
                        ui.label("Plano");
                        for (axis, name) in [
                            (Plane::XY, "Horizontal"),
                            (Plane::XZ, "Frontal"),
                            (Plane::YZ, "Lateral"),
                        ] {
                            if ui.selectable_value(&mut self.plane, axis, name).changed() {
                                self.clear_points();
                                self.fit = true;
                                self.selection = None;
                            }
                        }
                    }
                    if !matches!(self.mode, Mode::Kit(_))
                        && ui
                            .add(
                                egui::DragValue::new(&mut self.offset)
                                    .prefix("Deslocamento ")
                                    .suffix(" m")
                                    .speed(0.05),
                            )
                            .changed()
                    {
                        self.clear_points();
                    }
                    if self.mode.wall() {
                        ui.add(
                            egui::DragValue::new(&mut self.thickness)
                                .prefix("Espessura ")
                                .range(0.01..=20.)
                                .speed(0.01)
                                .suffix(" m"),
                        );
                        ui.add(
                            egui::DragValue::new(&mut self.height)
                                .prefix("Altura ")
                                .range(0.01..=1000.)
                                .speed(0.05)
                                .suffix(" m"),
                        );
                    }
                });
                if self.mode != Mode::Select {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Ponto (m)");
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.coordinate)
                                .desired_width(130.)
                                .hint_text("Ex.: 4,50 ; 3,00"),
                        );
                        if ui.button("Inserir ponto").clicked()
                            || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            match self
                                .coordinate
                                .split_once(';')
                                .and_then(|(a, b)| {
                                    Some([
                                        a.trim().replace(',', ".").parse::<f64>().ok()?,
                                        b.trim().replace(',', ".").parse::<f64>().ok()?,
                                    ])
                                })
                                .filter(|p| p.iter().all(|v| v.is_finite() && v.abs() <= 1e7))
                            {
                                Some(p) => match self.add(app, p) {
                                    Ok(()) => self.coordinate.clear(),
                                    Err(e) => app.status = e,
                                },
                                None => {
                                    app.status =
                                        "Separe as duas coordenadas por ponto e vírgula.".into()
                                }
                            }
                        }
                    });
                }
            });
        }
        let view = app
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.view)
            .expect("a vista de desenho é validada ao ativar a ferramenta");
        let mut drawing = if self.plane == Plane::XY {
            documentation::render_viewpoint(&app.project, view)
        } else {
            documentation::VectorDrawing {
                labels: vec![],
                wall_contour_end: 0,
                images: vec![],
                title: String::new(),
                lines: vec![],
            }
        };
        let sketch_ids: std::collections::HashSet<_> = app
            .project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Sketch(s) => Some(s.id.as_str()),
                _ => None,
            })
            .collect();
        drawing.wall_contour_end = drawing.lines[..drawing.wall_contour_end]
            .iter()
            .filter(|l| !sketch_ids.contains(l.element_id.as_str()))
            .count();
        drawing
            .lines
            .retain(|l| !sketch_ids.contains(l.element_id.as_str()));
        let shapes: Vec<_> = app
            .project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Sketch(s)
                    if s.level_id == self.level
                        && s.plane == self.plane
                        && (s.offset - self.offset).abs() < 1e-7 =>
                {
                    Some(s)
                }
                _ => None,
            })
            .collect();
        for s in &shapes {
            for pts in s.path().windows(2) {
                drawing.lines.push(documentation::DrawingLine {
                    start: pts[0],
                    end: pts[1],
                    element_id: s.id.clone(),
                });
            }
        }
        let (r, response) = ui.allocate_exact_size(
            ui.available_size().max(egui::vec2(100., 100.)),
            Sense::click_and_drag(),
        );
        if self.fit {
            self.camera.fit(r, &drawing);
            self.fit = false;
        }
        if response.dragged_by(PointerButton::Middle) {
            let d = ui.input(|i| i.pointer.delta());
            self.camera.center[0] -= f64::from(d.x) / self.camera.scale;
            self.camera.center[1] += f64::from(d.y) / self.camera.scale;
        }
        if let Some(pos) = response.hover_pos() {
            self.camera
                .zoom(r, pos, ui.input(|i| i.smooth_scroll_delta.y));
        }
        let response = response.on_hover_cursor(if self.mode == Mode::Select {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::Crosshair
        });
        let painter = ui.painter().with_clip_rect(r);
        painter.rect_filled(r, 0., Color32::from_rgb(24, 30, 35));
        self.camera.grid(r, &painter);
        let screen = |p| self.camera.screen(r, p);
        app.toolbox
            .paint_images(&app.project, &drawing, &painter, screen);
        let mut inside = None;
        for s in shapes.iter().filter(|s| s.kind == Kind::Face) {
            let mut mesh = egui::Mesh::default();
            for &point in &s.points {
                mesh.colored_vertex(screen(point), Color32::from_rgb(51, 82, 91));
            }
            for tri in sketch::triangles(&s.points).unwrap_or_default() {
                let pts = tri.map(|i| screen(s.points[i]));
                if let Some(pos) = response.hover_pos() {
                    let cross = |a: Pos2, b: Pos2| {
                        (b.x - a.x) * (pos.y - a.y) - (b.y - a.y) * (pos.x - a.x)
                    };
                    let c = [
                        cross(pts[0], pts[1]),
                        cross(pts[1], pts[2]),
                        cross(pts[2], pts[0]),
                    ];
                    if c.iter().all(|v| *v >= 0.) || c.iter().all(|v| *v <= 0.) {
                        inside = Some(s.id.clone());
                    }
                }
                mesh.add_triangle(tri[0] as u32, tri[1] as u32, tri[2] as u32);
            }
            painter.add(egui::Shape::mesh(mesh));
        }
        // Each wall strip is a closed convex contour emitted by the floor-plan renderer.
        // Paint the same contour used by the document, including openings and intersections.
        let wall_ids: std::collections::HashSet<_> = app
            .project
            .elements
            .iter()
            .filter_map(|e| {
                if let Element::Wall(w) = e {
                    Some(w.id.as_str())
                } else {
                    None
                }
            })
            .collect();
        let mut outline = Vec::new();
        for line in drawing
            .lines
            .iter()
            .take(drawing.wall_contour_end)
            .filter(|l| wall_ids.contains(l.element_id.as_str()))
        {
            outline.push(screen(line.start));
            if outline.first() != Some(&screen(line.end)) {
                continue;
            }
            if outline.len() >= 3 {
                let mut shape = egui::epaint::PathShape::convex_polygon(
                    std::mem::take(&mut outline),
                    Color32::from_rgb(85, 103, 111),
                    Stroke::NONE,
                );
                if let Some(pos) = response.hover_pos()
                    && shape
                        .points
                        .iter()
                        .zip(shape.points.iter().cycle().skip(1))
                        .fold(false, |inside, (a, b)| {
                            inside
                                ^ ((a.y > pos.y) != (b.y > pos.y)
                                    && pos.x < (b.x - a.x) * (pos.y - a.y) / (b.y - a.y) + a.x)
                        })
                {
                    inside = Some(line.element_id.clone());
                    if self.mode == Mode::Select {
                        shape.fill = Color32::from_rgb(89, 133, 145);
                    }
                }
                if self.selection.as_deref() == Some(line.element_id.as_str()) {
                    shape.fill = Color32::from_rgb(132, 113, 72);
                }
                painter.add(shape);
            } else {
                outline.clear();
            }
        }
        let active = Color32::from_rgb(79, 211, 184);
        let palette: std::collections::HashMap<_, _> = app
            .project
            .elements
            .iter()
            .filter_map(|e| match e {
                Element::Part(p) => Some((p.id.as_str(), {
                    let [r, g, b] = p.color.unwrap_or_else(|| crate::toolbox::tone(p.tool));
                    Color32::from_rgb(r, g, b)
                })),
                _ => None,
            })
            .collect();
        let group: std::collections::HashSet<_> = self.group.iter().collect();
        let line_color = |id: &String| {
            if self.selection.as_ref() == Some(id) || group.contains(id) {
                Color32::GOLD
            } else {
                palette
                    .get(id.as_str())
                    .copied()
                    .unwrap_or(Color32::LIGHT_GRAY)
            }
        };
        for l in &drawing.lines {
            let color = line_color(&l.element_id);
            painter.line_segment([screen(l.start), screen(l.end)], Stroke::new(1.5, color));
        }
        let mut text_hit = None;
        for (pt, text, id) in &drawing.labels {
            let pos = screen(*pt);
            let color = line_color(id);
            let galley =
                painter.layout_no_wrap(text.clone(), egui::FontId::proportional(14.), color);
            let bounds = Rect::from_center_size(pos, galley.size());
            painter.rect_filled(bounds.expand(2.), 2., Color32::from_rgb(24, 30, 35));
            painter.galley(bounds.min, galley, color);
            if response
                .hover_pos()
                .is_some_and(|p| bounds.expand(4.).contains(p))
            {
                text_hit = Some(id.clone());
            }
        }
        let mut clicked = None;
        if let Some(pos) = response.hover_pos() {
            let raw = self.camera.world(r, pos);
            let tol = 8. / self.camera.scale;
            let vertex = drawing
                .lines
                .iter()
                .flat_map(|l| [l.start, l.end])
                .chain(self.points.iter().copied())
                .filter(|v| sketch::distance(raw, *v) <= tol)
                .min_by(|a, b| sketch::distance(raw, *a).total_cmp(&sketch::distance(raw, *b)));
            let on_edge = drawing
                .lines
                .iter()
                .filter_map(|l| {
                    let a = l.start;
                    let b = l.end;
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let n = dx * dx + dy * dy;
                    if n < 1e-14 {
                        return None;
                    }
                    let t = (((raw[0] - a[0]) * dx + (raw[1] - a[1]) * dy) / n).clamp(0., 1.);
                    let v = [a[0] + t * dx, a[1] + t * dy];
                    let d = sketch::distance(raw, v);
                    (d <= tol * 0.65).then_some((d, v))
                })
                .min_by(|u, v| u.0.total_cmp(&v.0))
                .map(|(_, p)| p);
            let point = if ui.input(|i| i.modifiers.alt)
                || matches!(self.mode,Mode::Kit(a) if a.host()||a==Action::Marquee)
            {
                raw
            } else {
                vertex.or(on_edge).unwrap_or_else(|| {
                    let mut p = raw;
                    if let Some(a) = self.points.last() {
                        let dx = (p[0] - a[0]).abs();
                        let dy = (p[1] - a[1]).abs();
                        if dx < tol && dx < dy {
                            p[0] = a[0];
                        } else if dy < tol {
                            p[1] = a[1];
                        }
                    }
                    p
                })
            };
            let mut path = self.points.clone();
            path.push(point);
            if let Mode::Kit(a) = self.mode {
                if a == Action::Marquee && path.len() == 2 {
                    let bounds = Rect::from_two_pos(screen(path[0]), screen(path[1]));
                    painter.rect_filled(
                        bounds,
                        0.,
                        Color32::from_rgba_unmultiplied(63, 197, 175, 35),
                    );
                    painter.rect_stroke(
                        bounds,
                        0.,
                        Stroke::new(1.5, active),
                        egui::StrokeKind::Inside,
                    );
                    path.clear();
                } else if let Ok(preview) = self.ghost(app, a, point) {
                    for [u, v] in preview.lines {
                        painter.line_segment([screen(u), screen(v)], Stroke::new(1.8, active));
                    }
                    for (at, text) in preview.labels {
                        painter.text(
                            screen(at),
                            egui::Align2::CENTER_CENTER,
                            text,
                            egui::FontId::proportional(14.),
                            active,
                        );
                    }
                    path.clear();
                }
            }
            if matches!(self.mode, Mode::Arc | Mode::WallArc)
                && self.construction == Construction::Circumference
                && path.len() >= 3
            {
                if let Some(c) = tangent_circles([
                    Constraint::Point(path[0]),
                    Constraint::Point(path[1]),
                    Constraint::Point(path[2]),
                ])
                .first()
                {
                    if path.len() == 3 {
                        path = c.outline();
                    } else if let Ok([a, m, b]) = c.arc(path[0], point, self.clockwise) {
                        path = sketch::arc(a, m, b).unwrap_or(path);
                    }
                }
            } else if self.mode == Mode::WallArc && self.construction == Construction::Tangent {
                path.clear();
                for c in &self.solutions {
                    painter.circle_stroke(
                        screen(c.center),
                        (c.radius * self.camera.scale) as f32,
                        Stroke::new(1., Color32::GRAY),
                    );
                }
                if let Some(c) = self.nearest_circle(point) {
                    path = c.outline();
                }
                for c in &self.constraints {
                    match *c {
                        Constraint::Point(p) => {
                            painter.circle_filled(screen(p), 4., active);
                        }
                        Constraint::Line(a, b) => {
                            painter.line_segment([screen(a), screen(b)], Stroke::new(2., active));
                        }
                    }
                }
            } else if matches!(self.mode, Mode::Arc | Mode::WallArc)
                && self.construction == Construction::Center
                && path.len() >= 2
            {
                if let Ok(c) = Circle::through(path[0], path[1]) {
                    if path.len() == 3 {
                        if let Ok([a, m, b]) = c.arc(path[1], point, self.clockwise) {
                            path = sketch::arc(a, m, b).unwrap_or(path);
                        }
                    } else if self.full && self.mode == Mode::WallArc {
                        path = c.outline();
                    }
                }
            } else if matches!(self.mode, Mode::Arc | Mode::WallArc) && path.len() == 3 {
                path = sketch::arc(path[0], path[1], path[2]).unwrap_or(path);
            }
            if matches!(self.mode, Mode::Rect | Mode::WallRect) && path.len() == 2 {
                path = rect_points(path[0], point);
                path.push(path[0]);
            }
            if self.mode.wall() && self.mode != Mode::WallPolygon {
                let width = (self.thickness * self.camera.scale) as f32;
                for pair in path.windows(2) {
                    painter.line_segment(
                        [screen(pair[0]), screen(pair[1])],
                        Stroke::new(width.max(1.), Color32::from_rgb(47, 99, 95)),
                    );
                }
            }
            for pair in path.windows(2) {
                painter.line_segment([screen(pair[0]), screen(pair[1])], Stroke::new(2., active));
            }
            if self.mode != Mode::Select {
                for &fixed in &self.points {
                    painter.circle_filled(screen(fixed), 3., active);
                }
                let close = self.points.len() >= 3
                    && self.points.first() == Some(&point)
                    && (matches!(
                        self.mode,
                        Mode::Line | Mode::Face | Mode::WallPolygon | Mode::WallChain
                    ) || matches!(self.mode,Mode::Kit(a) if a.input()==Input::Polygon));
                if close {
                    painter.circle_stroke(screen(point), 8., Stroke::new(2., active));
                }
                let caption = if self.mode == Mode::Kit(Action::Measure) && !self.points.is_empty()
                {
                    Some(placement::measure(&path))
                } else if close {
                    Some("Fechar contorno".to_owned())
                } else if let Some(&last) = self.points.last() {
                    if matches!(self.mode, Mode::Rect | Mode::WallRect)
                        || matches!(self.mode, Mode::Kit(a) if a.input()==Input::Rect)
                    {
                        Some(format!(
                            "{:.2} × {:.2} m",
                            (point[0] - last[0]).abs(),
                            (point[1] - last[1]).abs()
                        ))
                    } else if !matches!(self.mode, Mode::Arc | Mode::WallArc) {
                        Some(format!("{:.2} m", sketch::distance(last, point)))
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(text) = caption {
                    let label = painter.layout_no_wrap(
                        text.replace('.', ","),
                        egui::FontId::proportional(13.),
                        Color32::WHITE,
                    );
                    let size = label.size() + egui::vec2(12., 6.);
                    let x = (pos.x + 14.).min(r.right() - size.x).max(r.left());
                    let y = (pos.y + 16.).min(r.bottom() - size.y).max(r.top());
                    let box_rect = Rect::from_min_size(Pos2::new(x, y), size);
                    painter.rect_filled(box_rect, 4., Color32::from_rgb(32, 64, 64));
                    painter.galley(box_rect.min + egui::vec2(6., 3.), label, Color32::WHITE);
                }
            }
            if self.mode != Mode::Select && vertex.is_some() && !ui.input(|i| i.modifiers.alt) {
                painter.circle_stroke(screen(point), 5., Stroke::new(2., Color32::GOLD));
            }
            if response.clicked_by(PointerButton::Primary) {
                if self.mode == Mode::Select {
                    self.selection = drawing
                        .lines
                        .iter()
                        .filter_map(|l| {
                            let d = segment_distance(raw, l.start, l.end);
                            (d < tol).then_some((d, l.element_id.clone()))
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, id)| id)
                        .or(inside);
                    if text_hit.is_some() {
                        self.selection = text_hit;
                    }
                    if response.double_clicked()
                        && let Some(id) = &self.selection
                        && let Some(e) = app.project.elements.iter().find(|e| e.id() == id)
                    {
                        match e {
                            Element::Part(p) => app.toolbox.edit = Some(p.clone()),
                            Element::Wall(w) => app.wall_editor = Some(w.clone()),
                            _ => {}
                        }
                    }
                } else {
                    if self.mode == Mode::WallArc
                        && self.construction == Construction::Tangent
                        && vertex.is_none()
                        && !ui.input(|i| i.modifiers.alt)
                    {
                        self.next_constraint = drawing
                            .lines
                            .iter()
                            .map(|l| (segment_distance(raw, l.start, l.end), l))
                            .filter(|(d, _)| *d <= tol)
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .map(|(_, l)| Constraint::Line(l.start, l.end));
                    }
                    clicked = Some(point);
                }
            }
        }
        if let Some(p) = clicked {
            if let Err(e) = self.add(app, p) {
                app.status = e;
            }
            ui.ctx().request_repaint();
        }
        if !app.toolbox.open
            && app.toolbox.edit.is_none()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            if self.points.is_empty() && self.constraints.is_empty() {
                self.change_tool(Mode::Select);
                self.selection = None;
            } else {
                self.clear_points();
            }
        }
        if self.plane == Plane::XY {
            app.plan_view = Some((self.view.clone(), self.camera));
        }
        if let Some(d) = pull {
            app.start_pull(None);
            let z = app.project.level_elevation(&d.level_id);
            let (mut low, mut high) = (d.points[0], d.points[0]);
            for p in &d.points {
                for j in 0..2 {
                    low[j] = low[j].min(p[j]);
                    high[j] = high[j].max(p[j]);
                }
            }
            let camera = &mut app.project.workspace.camera;
            let size = sketch::distance(low, high).max(0.2);
            camera.target = d.plane.point(
                [(low[0] + high[0]) / 2., (low[1] + high[1]) / 2.],
                d.offset + d.depth / 2.,
                z,
            );
            camera.yaw_deg = 35.;
            camera.pitch_deg = -28.;
            camera.projection = ProjectionMode::Perspective;
            camera.distance_m = size.max(d.depth.abs()) * 2.2;
            close = true;
        }
        close
    }
}
impl StudioApp {
    pub(super) fn begin_author(&mut self, mode: Mode) {
        if let Some(a) = &mut self.author
            && a.view == self.active_viewpoint
            && a.level == self.active_level
            && !self.preview_sheet
        {
            self.status = "Use a roda para ampliar e o botão do meio para mover.".into();
            a.change_tool(mode);
            return;
        }
        let (level, view) = self.prepare_plan();
        let camera = self
            .plan_view
            .as_ref()
            .filter(|(id, _)| id == &view)
            .map(|(_, cam)| *cam);
        self.author = Some(Author {
            mode,
            construction: Construction::Three,
            full: false,
            clockwise: false,
            constraints: vec![],
            next_constraint: None,
            solutions: vec![],
            plane: Plane::XY,
            offset: 0.,
            level,
            view,
            points: vec![],
            camera: camera.unwrap_or(PlanView {
                center: [0.; 2],
                scale: 50.,
            }),
            fit: camera.is_none(),
            coordinate: String::new(),
            thickness: 0.15,
            height: 2.8,
            selection: None,
            group: Vec::new(),
            prototype: None,
        });
    }
    pub(super) fn draw_author(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(mut a) = self.author.take() else {
            return false;
        };
        if a.level != self.active_level || a.view != self.active_viewpoint {
            return false;
        }
        if !a.draw(self, ui) {
            self.author = Some(a);
        }
        true
    }
}

impl StudioApp {
    pub(super) fn building_controls(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Referências de nível", |ui| {
            ui.label("Referência para novos pavimentos");
            egui::ComboBox::from_id_salt("nivel-edificacao")
                .selected_text(if self.building.is_empty() {
                    "Global"
                } else {
                    &self.building
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.building, String::new(), "Global");
                    for b in self.project.buildings.keys() {
                        ui.selectable_value(&mut self.building, b.clone(), b);
                    }
                });
            ui.label("Nome da edificação");
            ui.text_edit_singleline(&mut self.building_name);
            ui.add(
                egui::DragValue::new(&mut self.building_origin)
                    .prefix("Cota da origem ")
                    .suffix(" m")
                    .speed(0.1),
            );
            if ui.button("Criar edificação").clicked() {
                let name = self.building_name.trim().to_owned();
                if name.is_empty()
                    || self.project.buildings.contains_key(&name)
                    || !self.building_origin.is_finite()
                {
                    self.status = "Informe um nome único e uma cota válida.".into();
                } else {
                    self.project
                        .buildings
                        .insert(name.clone(), self.building_origin);
                    self.building = name;
                }
            }
            if !self.building.is_empty() && ui.button("Mover origem para a cota indicada").clicked()
            {
                self.status = self
                    .project
                    .move_building(&self.building, self.building_origin)
                    .map(|_| "Origem e níveis atualizados.".to_owned())
                    .unwrap_or_else(|e| e);
            }
            if ui.button("Usar referência no pavimento ativo").clicked() {
                if self.building.is_empty() {
                    self.project.level_buildings.remove(&self.active_level);
                } else {
                    self.project
                        .level_buildings
                        .insert(self.active_level.clone(), self.building.clone());
                }
                self.status =
                    "Referência alterada. A posição física do nível foi preservada.".into();
            }
            if let Some(l) = self
                .project
                .levels
                .iter()
                .find(|l| l.id == self.active_level)
            {
                let owner = self.project.level_buildings.get(&l.id);
                let origin = owner
                    .and_then(|b| self.project.buildings.get(b))
                    .copied()
                    .unwrap_or(0.);
                ui.label(format!(
                    "{} · {} · cota global {:.3} m",
                    l.name,
                    owner.map_or("Global", String::as_str),
                    l.elevation_m
                ));
                let mut local = l.elevation_m - origin;
                if ui
                    .add(
                        egui::DragValue::new(&mut local)
                            .prefix("Cota na referência ")
                            .suffix(" m")
                            .speed(0.05),
                    )
                    .changed()
                    && let Err(e) = self
                        .project
                        .set_level_elevation(&self.active_level, origin + local)
                {
                    self.status = e;
                }
            }
        });
    }
    pub(super) fn search_navigator(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::TextEdit::singleline(&mut self.nav_query).hint_text("Buscar no projeto…"));
        let q = self.nav_query.trim().to_lowercase();
        if q.is_empty() {
            return;
        }
        let w = &self.project.workspace;
        let mut found = Vec::new();
        for (kind, items) in [
            (
                "Projeto",
                w.viewpoints
                    .iter()
                    .map(|v| (&v.id, &v.title))
                    .collect::<Vec<_>>(),
            ),
            (
                "Vista",
                w.saved_views.iter().map(|v| (&v.id, &v.title)).collect(),
            ),
            (
                "Prancha",
                w.sheets.iter().map(|v| (&v.id, &v.title)).collect(),
            ),
            (
                "Tabela",
                w.schedules.iter().map(|v| (&v.id, &v.title)).collect(),
            ),
            (
                "Publicação",
                w.publisher_sets.iter().map(|v| (&v.id, &v.title)).collect(),
            ),
        ] {
            for (id, title) in items {
                if title.to_lowercase().contains(&q)
                    || id.to_lowercase().contains(&q)
                    || (kind == "Prancha"
                        && w.sheets
                            .iter()
                            .any(|s| &s.id == id && s.number.to_lowercase().contains(&q)))
                {
                    found.push((kind, id.clone(), title.clone()));
                }
            }
        }
        if found.is_empty() {
            ui.label("Nenhum item encontrado.");
        }
        egui::ScrollArea::vertical()
            .id_salt("resultados-navegador")
            .max_height(160.)
            .show(ui, |ui| {
                for (kind, id, title) in found {
                    if ui.button(format!("{kind} · {title}")).clicked() {
                        match kind {
                            "Projeto" => {
                                self.tab = NavigatorTab::ProjectMap;
                                self.activate_viewpoint(&id);
                            }
                            "Vista" => {
                                self.tab = NavigatorTab::SavedViews;
                                self.activate_saved_view(&id);
                            }
                            "Prancha" => {
                                self.tab = NavigatorTab::Layouts;
                                self.selected_sheet = id;
                                self.preview_sheet = true;
                            }
                            "Tabela" => {
                                self.tab = NavigatorTab::SavedViews;
                                self.selected_schedule = id;
                            }
                            _ => {
                                self.tab = NavigatorTab::Publisher;
                                self.active_publisher = id;
                            }
                        }
                        self.nav_query.clear();
                    }
                }
            });
    }
}
impl Author {
    fn clear_points(&mut self) {
        self.points.clear();
        self.constraints.clear();
        self.solutions.clear();
        self.next_constraint = None;
    }
    fn curve_input(&mut self, app: &mut StudioApp, p: Point) -> Result<(), String> {
        let (start, via, end, center) = match self.construction {
            Construction::Tangent => {
                if self.solutions.is_empty() {
                    let c = self.next_constraint.take().unwrap_or(Constraint::Point(p));
                    self.constraints.push(c);
                    if self.constraints.len() < 3 {
                        return Ok(());
                    }
                    self.solutions = tangent_circles([
                        self.constraints[0],
                        self.constraints[1],
                        self.constraints[2],
                    ]);
                    if self.solutions.is_empty() {
                        self.clear_points();
                        return Err(
                            "Sem círculo determinado. Escolha três novas referências.".into()
                        );
                    }
                    if self.solutions.len() > 1 {
                        app.status = format!(
                            "{} círculos possíveis. Clique no contorno desejado.",
                            self.solutions.len()
                        );
                        return Ok(());
                    }
                }
                let Some(c) = self.nearest_circle(p) else {
                    return Err("Selecione a circunferência.".into());
                };
                let a = [c.center[0] + c.radius, c.center[1]];
                (a, None, a, Some(c.center))
            }
            Construction::Circumference => {
                if self.points.len() < 2 {
                    if self.points.iter().any(|v| sketch::distance(*v, p) < 1e-7) {
                        return Err("Escolha três pontos distintos.".into());
                    }
                    self.points.push(p);
                    return Ok(());
                }
                let third = self.points.get(2).copied().unwrap_or(p);
                let c = tangent_circles([
                    Constraint::Point(self.points[0]),
                    Constraint::Point(self.points[1]),
                    Constraint::Point(third),
                ])
                .into_iter()
                .next()
                .ok_or("Três pontos colineares não determinam uma circunferência.")?;
                if self.mode == Mode::WallArc && self.full {
                    let start = self.points[0];
                    (start, None, start, Some(c.center))
                } else if self.points.len() == 2 {
                    self.points.push(p);
                    return Ok(());
                } else {
                    let [a, m, b] = c.arc(self.points[0], p, self.clockwise)?;
                    (a, Some(m), b, None)
                }
            }
            Construction::Center => {
                if self.points.is_empty() {
                    self.points.push(p);
                    return Ok(());
                }
                let origin = self.points[0];
                let start = *self.points.get(1).unwrap_or(&p);
                let c = Circle::through(origin, start)?;
                if self.full && self.mode == Mode::WallArc {
                    (start, None, start, Some(origin))
                } else if self.points.len() == 1 {
                    self.points.push(p);
                    return Ok(());
                } else {
                    let [a, b, d] = c.arc(start, p, self.clockwise)?;
                    (a, Some(b), d, None)
                }
            }
            Construction::Three => unreachable!(),
        };
        let mut next = app.project.workspace.next_id;
        let id = loop {
            let id = format!("modelo-{next}");
            next = next.checked_add(1).ok_or("IDs esgotados")?;
            if !app.project.elements.iter().any(|e| e.id() == id) {
                break id;
            }
        };
        let element = if self.mode == Mode::Arc {
            self.make(
                id.clone(),
                Kind::Arc,
                vec![start, via.ok_or("Arco sem ponto intermediário.")?, end],
            )
        } else {
            Element::Wall(Wall {
                id: id.clone(),
                level_id: self.level.clone(),
                start,
                end,
                curve_via: via,
                circle_center: center.map(Box::new),
                clockwise: self.clockwise,
                base_offset_m: self.offset,
                height_m: self.height,
                thickness_m: self.thickness,
                ..Default::default()
            })
        };
        let mut items = vec![element];
        if let Element::Sketch(s) = &items[0]
            && let Some(boundary) = s.close_with(app.project.elements.iter().filter_map(|e| {
                if let Element::Sketch(s) = e {
                    Some(s)
                } else {
                    None
                }
            }))
        {
            let face_id = loop {
                let candidate = format!("modelo-{next}");
                next = next.checked_add(1).ok_or("IDs esgotados")?;
                if !app.project.elements.iter().any(|e| e.id() == candidate) {
                    break candidate;
                }
            };
            items.push(self.make(face_id, Kind::Face, boundary));
        }
        let selected = items.last().map(|e| e.id().to_owned());
        app.cad.history.insert_batch(&mut app.project, items)?;
        self.selection = selected;
        app.project.workspace.next_id = next;
        self.clear_points();
        Ok(())
    }
    fn nearest_circle(&self, p: Point) -> Option<Circle> {
        self.solutions
            .iter()
            .min_by(|a, b| {
                (sketch::distance(p, a.center) - a.radius)
                    .abs()
                    .total_cmp(&(sketch::distance(p, b.center) - b.radius).abs())
            })
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::tests::{button, click, frame};
    use egui::{Event, Key, Modifiers};

    #[test]
    fn welcome_wall_opens_the_editor_from_a_3d_click() {
        let ctx = egui::Context::default();
        studio::theme(&ctx);
        let mut app = StudioApp::default();
        app.new_project();
        frame(&ctx, &mut app, vec![]);
        let output = frame(&ctx, &mut app, vec![]);
        let card = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Parede" && text.pos.y > 200. => {
                    Some(text.pos + text.galley.size() * 0.5)
                }
                _ => None,
            })
            .expect("Cartão de parede na área inicial");
        click(&ctx, &mut app, card);
        assert!(
            app.author
                .as_ref()
                .is_some_and(|tool| tool.mode == Mode::Wall)
        );
        frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(Pos2::new(490., 430.))],
        );
        click(&ctx, &mut app, Pos2::new(490., 430.));
        click(&ctx, &mut app, Pos2::new(780., 430.));
        let [Element::Wall(wall)] = app.project.elements.as_slice() else {
            panic!("A parede deve ser criada em dois cliques");
        };
        let id = wall.id.clone();
        button(&ctx, &mut app, "Modelo 3D");
        let output = frame(&ctx, &mut app, vec![]);
        let canvas = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(path) if path.fill == Color32::from_rgb(25, 30, 37) => {
                    Some(path.rect)
                }
                _ => None,
            })
            .expect("Vista 3D enquadrada na única parede");
        click(&ctx, &mut app, canvas.center());
        button(&ctx, &mut app, "Editar parede");
        assert_eq!(app.wall_editor.unwrap().id, id);
    }

    #[test]
    fn desktop_draw_face_lift_save_and_restore() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        button(&ctx, &mut app, "Retângulo");
        click(&ctx, &mut app, Pos2::new(430., 490.));
        click(&ctx, &mut app, Pos2::new(650., 350.));
        let Element::Sketch(s) = &app.project.elements[0] else {
            panic!("Face esperada")
        };
        let id = s.id.clone();
        button(&ctx, &mut app, "Puxar face em 3D");
        let output = frame(&ctx, &mut app, vec![Event::PointerMoved(Pos2::ZERO)]);
        let center = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Path(p) if p.closed && p.fill == Color32::from_rgb(143, 173, 178) => {
                    Some(
                        (p.points.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2())
                            / p.points.len() as f32)
                            .to_pos2(),
                    )
                }
                _ => None,
            })
            .expect("A face deve ter preenchimento em 3D");
        click(&ctx, &mut app, center);
        frame(
            &ctx,
            &mut app,
            vec![
                Event::Text("2,50".into()),
                Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
        let Element::Extrusion(s) = &app.project.elements[0] else {
            panic!("Extrusão esperada: {}", app.status)
        };
        assert_eq!(s.height_m, 2.5);
        assert_eq!(s.id, id);
        assert_eq!(app.project.elements.len(), 1);
        app.cad.step(&mut app.project, false);
        assert!(matches!(app.project.elements[0], Element::Sketch(_)));
        app.cad.step(&mut app.project, true);
        let path =
            std::env::temp_dir().join(format!("civil-author-{}.bim.json", std::process::id()));
        app.file_path = path.to_str().unwrap().into();
        let saved = app.project.clone();
        app.save_project();
        app.new_project();
        app.open_from(&path);
        assert_eq!(saved, app.project);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn walls_and_building_level_through_controls() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        app.project.buildings.insert("Torre".into(), 40.);
        app.building = "Torre".into();
        app.story_name = "Mezanino".into();
        app.story_elevation = 3.2;
        app.add_story();
        assert_eq!(app.project.level_elevation(&app.active_level), 43.2);
        button(&ctx, &mut app, "Parede");
        button(&ctx, &mut app, "Forma da parede");
        button(&ctx, &mut app, "Recinto");
        click(&ctx, &mut app, Pos2::new(420., 475.));
        click(&ctx, &mut app, Pos2::new(620., 340.));
        assert_eq!(app.project.elements.len(), 4);
        button(&ctx, &mut app, "Editar parede");
        let mut w = app.wall_editor.take().unwrap();
        w.thickness_m = 0.24;
        assert!(app.apply_wall(w));
        app.cad.step(&mut app.project, false);
        app.cad.step(&mut app.project, false);
        assert!(app.project.elements.is_empty());
    }
    #[test]
    fn circular_wall_from_plan_clicks_and_undo() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        button(&ctx, &mut app, "Parede");
        button(&ctx, &mut app, "Forma da parede");
        button(&ctx, &mut app, "Parede curva");
        button(&ctx, &mut app, "Centro e raio");
        button(&ctx, &mut app, "Círculo completo");
        click(&ctx, &mut app, Pos2::new(470., 510.));
        click(&ctx, &mut app, Pos2::new(620., 510.));
        let [Element::Wall(w)] = app.project.elements.as_slice() else {
            panic!("Esperada uma parede circular: {}", app.status)
        };
        assert!(w.circle_center.is_some());
        near_full_circle(w);
        button(&ctx, &mut app, "Desfazer");
        assert!(app.project.elements.is_empty());
    }
    fn near_full_circle(w: &Wall) {
        assert!((w.circle().unwrap().3.abs() - std::f64::consts::TAU).abs() < 1e-8);
    }
}
