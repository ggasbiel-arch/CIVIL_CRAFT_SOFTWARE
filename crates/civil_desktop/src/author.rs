use super::*;
use crate::plan::PlanView;
use civil_core::circle::{Circle, Constraint, tangent_circles};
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
    fn wall(self) -> bool {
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
        ui.horizontal_wrapped(|ui| {
            for m in [
                Mode::Select,
                Mode::Line,
                Mode::Arc,
                Mode::Face,
                Mode::Rect,
                Mode::Wall,
                Mode::WallChain,
                Mode::WallRect,
                Mode::WallArc,
                Mode::WallPolygon,
            ] {
                if ui.selectable_value(&mut self.mode, m, m.label()).clicked() {
                    self.clear_points();
                    if m == Mode::Arc && self.construction == Construction::Tangent {
                        self.construction = Construction::Three;
                    }
                    if m.wall() {
                        self.plane = Plane::XY;
                    }
                }
            }
        });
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
        ui.horizontal_wrapped(|ui| {
            if !self.mode.wall() {
                ui.label("Plano");
                for (axis, name) in [(Plane::XY, "XY"), (Plane::XZ, "XZ"), (Plane::YZ, "YZ")] {
                    if ui.selectable_value(&mut self.plane, axis, name).changed() {
                        self.clear_points();
                        self.fit = true;
                        self.selection = None;
                    }
                }
            }
            if ui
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
            for (name, f, ok) in [
                ("Desfazer", false, app.cad.history.can_undo()),
                ("Refazer", true, app.cad.history.can_redo()),
            ] {
                if ui.add_enabled(ok, egui::Button::new(name)).clicked() {
                    app.cad.step(&mut app.project, f);
                    self.clear_points();
                    self.selection = None;
                }
            }
            if (!self.points.is_empty() || !self.constraints.is_empty())
                && ui.button("Encerrar traçado").clicked()
            {
                self.clear_points();
            }
            if ui.button("Concluir desenho").clicked() {
                close = true;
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
                            app.status = "Separe as duas coordenadas por ponto e vírgula.".into()
                        }
                    }
                }
            });
        }
        let sel = self
            .selection
            .as_ref()
            .and_then(|id| app.project.elements.iter().find(|e| e.id() == id));
        if let Some(e) = sel {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Selecionado · {}", e.id()));
                match e {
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
            });
        }
        if self.mode == Mode::Select
            && let Some(id) = self.selection.clone()
            && ui.button("Excluir elemento selecionado").clicked()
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
        let hint = match self.mode {
            Mode::Arc | Mode::WallArc if self.construction == Construction::Circumference => {
                "Marque três pontos da circunferência. Para um arco, o quarto clique define a direção final."
            }
            Mode::WallArc if self.construction == Construction::Tangent => {
                if self.solutions.is_empty() {
                    "Clique em três referências: uma borda reta ou um ponto. Alt força um ponto livre."
                } else {
                    "Clique na circunferência que deseja usar."
                }
            }
            Mode::Arc | Mode::WallArc if self.construction == Construction::Center => {
                "Marque o centro, um ponto do raio e, para um arco, sua direção final."
            }
            Mode::Arc | Mode::WallArc => "Clique no início, em um ponto do arco e no fim.",
            Mode::Line | Mode::Face | Mode::WallPolygon => {
                "Clique nos vértices. Volte ao início para fechar a face."
            }
            Mode::Rect | Mode::WallRect => "Clique em dois cantos opostos.",
            Mode::Select => "Clique no contorno ou no interior de uma face.",
            _ => "Clique no início e no fim da parede.",
        };
        ui.label(hint);
        let view = app
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.view)
            .unwrap();
        let mut drawing = if self.plane == Plane::XY {
            documentation::render_viewpoint(&app.project, view)
        } else {
            documentation::VectorDrawing {
                title: String::new(),
                lines: vec![],
            }
        };
        drawing.lines.retain(|l| {
            !app.project
                .elements
                .iter()
                .any(|e| matches!(e,Element::Sketch(s) if s.id==l.element_id))
        });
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
        let painter = ui.painter().with_clip_rect(r);
        painter.rect_filled(r, 0., Color32::from_rgb(24, 30, 35));
        self.camera.grid(r, &painter);
        let screen = |p| self.camera.screen(r, p);
        let mut inside = None;
        for s in shapes.iter().filter(|s| s.kind == Kind::Face) {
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
                painter.add(egui::Shape::convex_polygon(
                    pts.to_vec(),
                    Color32::from_rgb(51, 82, 91),
                    Stroke::NONE,
                ));
            }
        }
        let active = Color32::from_rgb(79, 211, 184);
        for l in &drawing.lines {
            let color = if self.selection.as_deref() == Some(l.element_id.as_str()) {
                Color32::GOLD
            } else {
                Color32::LIGHT_GRAY
            };
            painter.line_segment([screen(l.start), screen(l.end)], Stroke::new(1.5, color));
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
            let point = if ui.input(|i| i.modifiers.alt) {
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
            for pair in path.windows(2) {
                painter.line_segment([screen(pair[0]), screen(pair[1])], Stroke::new(2., active));
            }
            if vertex.is_some() {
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
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.clear_points();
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
        self.begin_rectangle();
        let tool = self.rectangle.take().unwrap();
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
            level: tool.level,
            view: tool.view,
            points: vec![],
            camera: PlanView {
                center: [0.; 2],
                scale: 50.,
            },
            fit: true,
            coordinate: String::new(),
            thickness: 0.15,
            height: 2.8,
            selection: None,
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
        ui.add(
            egui::TextEdit::singleline(&mut self.nav_query).hint_text("Buscar em todos os mapas"),
        );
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
                if title.to_lowercase().contains(&q) || id.to_lowercase().contains(&q) {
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
    fn desktop_draw_face_lift_save_and_restore() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        button(&ctx, &mut app, "Desenhar");
        button(&ctx, &mut app, "Retângulo livre");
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
        app.open_project();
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
