use super::*;
use civil_core::documentation::{Point2, VectorDrawing};
use civil_core::geometry::TOLERANCE_M;

const ACCENT: Color32 = Color32::from_rgb(83, 206, 185);
const SNAP: Color32 = Color32::from_rgb(252, 197, 95);

#[derive(Clone, Copy, Debug)]
enum Draft {
    First,
    Opposite { first: Point2 },
    Review { first: Point2, opposite: Point2 },
}
#[derive(Clone, Copy)]
pub(super) struct PlanView {
    pub(super) center: Point2,
    pub(super) scale: f64,
}
impl PlanView {
    pub(super) fn screen(self, r: Rect, p: Point2) -> Pos2 {
        r.center()
            + egui::vec2(
                ((p[0] - self.center[0]) * self.scale) as f32,
                ((self.center[1] - p[1]) * self.scale) as f32,
            )
    }
    pub(super) fn world(self, r: Rect, p: Pos2) -> Point2 {
        [
            self.center[0] + f64::from(p.x - r.center().x) / self.scale,
            self.center[1] - f64::from(p.y - r.center().y) / self.scale,
        ]
    }
    pub(super) fn fit(&mut self, r: Rect, drawing: &VectorDrawing) {
        if let Some((lo, hi)) = drawing.bounds() {
            self.center = [lo[0] * 0.5 + hi[0] * 0.5, lo[1] * 0.5 + hi[1] * 0.5];
            self.scale = (f64::from(r.width()) / (hi[0] - lo[0]).max(1.))
                .min(f64::from(r.height()) / (hi[1] - lo[1]).max(1.))
                * 0.72;
            self.scale = self.scale.clamp(0.00001, 100000.);
        } else {
            self.center = [0.; 2];
            self.scale = (f64::from(r.height()) / 12.).clamp(1., 120.);
        }
    }
    pub(super) fn zoom(&mut self, r: Rect, pos: Pos2, scroll: f32) {
        let fixed = self.world(r, pos);
        self.scale =
            (self.scale * (f64::from(scroll) * 0.003).clamp(-2., 2.).exp()).clamp(0.00001, 100000.);
        let moved = self.world(r, pos);
        for i in 0..2 {
            self.center[i] += fixed[i] - moved[i];
        }
    }
    pub(super) fn grid(self, r: Rect, painter: &egui::Painter) {
        let target = 55. / self.scale;
        let base = 10f64.powf(target.log10().floor());
        let step = [1., 2., 5., 10.]
            .into_iter()
            .map(|v| v * base)
            .find(|v| *v >= target)
            .unwrap_or(base * 10.);
        let lo = self.world(r, r.left_bottom());
        let hi = self.world(r, r.right_top());
        for axis in 0..2 {
            let first = (lo[axis] / step).ceil();
            let count = ((hi[axis] - lo[axis]) / step).ceil() as usize;
            for n in 0..=count.min(500) {
                let value = (first + n as f64) * step;
                let mut a = lo;
                let mut b = hi;
                a[axis] = value;
                b[axis] = value;
                let color = if value == 0. {
                    if axis == 1 {
                        Color32::from_rgb(150, 80, 80)
                    } else {
                        Color32::from_rgb(71, 128, 95)
                    }
                } else {
                    Color32::from_rgb(50, 60, 67)
                };
                painter.line_segment(
                    [self.screen(r, a), self.screen(r, b)],
                    Stroke::new(1., color),
                );
            }
        }
    }
}

struct Target {
    point: Point2,
    label: &'static str,
}
fn snap(raw: Point2, origin: Point2, drawing: &VectorDrawing, tolerance: f64) -> Target {
    let distance = |p: Point2| (raw[0] - p[0]).hypot(raw[1] - p[1]);
    let closest = drawing
        .lines
        .iter()
        .flat_map(|l| [l.start, l.end])
        .map(|p| (p, distance(p)))
        .filter(|(_, d)| *d <= tolerance)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((point, _)) = closest {
        return Target {
            point,
            label: "Vértice",
        };
    }
    let dx = (raw[0] - origin[0]).abs();
    let dy = (raw[1] - origin[1]).abs();
    if distance(origin) <= tolerance {
        return Target {
            point: origin,
            label: "Referência",
        };
    }
    if dy <= tolerance && dy <= dx {
        return Target {
            point: [raw[0], origin[1]],
            label: "Eixo X",
        };
    }
    if dx <= tolerance {
        return Target {
            point: [origin[0], raw[1]],
            label: "Eixo Y",
        };
    }
    Target {
        point: raw,
        label: "",
    }
}

fn length(value: &str, name: &str) -> Result<f64, String> {
    let value = value
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n > TOLERANCE_M && *n <= 1e7);
    value.ok_or_else(|| {
        format!("{name}: informe uma medida positiva em metros dentro dos limites do modelo.")
    })
}

pub(super) struct RectangleTool {
    pub(super) level: String,
    pub(super) view: String,
    pub(super) fit: bool,
    camera: PlanView,
    phase: Draft,
    width: String,
    depth: String,
    height: String,
    error: String,
}
impl RectangleTool {
    fn new(level: String, view: String) -> Self {
        Self {
            level,
            view,
            fit: true,
            camera: PlanView {
                center: [0.; 2],
                scale: 55.,
            },
            phase: Draft::First,
            width: String::new(),
            depth: String::new(),
            height: "2,80".into(),
            error: String::new(),
        }
    }
    pub(super) fn restart(&mut self) {
        self.phase = Draft::First;
        self.width.clear();
        self.depth.clear();
        self.error.clear();
    }
    fn end(&self, a: Point2, mut b: Point2) -> Result<Point2, String> {
        for (axis, input, label) in [
            (0, &self.width, "Largura"),
            (1, &self.depth, "Profundidade"),
        ] {
            if !input.trim().is_empty() {
                let direction = if b[axis] < a[axis] { -1. } else { 1. };
                b[axis] = a[axis] + direction * length(input, label)?;
            }
            if (b[axis] - a[axis]).abs() <= TOLERANCE_M {
                return Err(format!(
                    "{label} insuficiente. Escolha um canto oposto fora do eixo."
                ));
            }
        }
        Ok(b)
    }
    pub(super) fn pull_draft(
        &self,
        project: &Project,
    ) -> Result<civil_core::geometry::Extrusion, String> {
        let Draft::Review { first, opposite } = self.phase else {
            return Err("Escolha os dois cantos na planta antes de puxar.".into());
        };
        let b = self.end(first, opposite)?;
        let mut id = String::from("perfil-em-edicao");
        while project.elements.iter().any(|e| e.id() == id) {
            id.push('_');
        }
        Ok(civil_core::geometry::Extrusion {
            id,
            level_id: self.level.clone(),
            profile: vec![first, [b[0], first[1]], b, [first[0], b[1]]],
            height_m: 0.,
            translation_m: [0.; 3],
            properties: Default::default(),
        })
    }
    fn commit(&mut self, project: &mut Project, cad: &mut cad::Cad) -> Result<String, String> {
        let Draft::Review { first, opposite } = self.phase else {
            return Err("Escolha os dois cantos na planta.".into());
        };
        let b = self.end(first, opposite)?;
        let height = length(&self.height, "Altura")?;
        let ring = vec![first, [b[0], first[1]], b, [first[0], b[1]]];
        cad.store_profile(project, &self.level, ring, [0.; 3], height, None)?;
        self.restart();
        Ok(format!(
            "Retângulo extrudado · {:.3} × {:.3} × {:.3} m",
            (b[0] - first[0]).abs(),
            (b[1] - first[1]).abs(),
            height
        ))
    }
    fn click(&mut self, p: Point2) {
        self.error.clear();
        match self.phase {
            Draft::First => self.phase = Draft::Opposite { first: p },
            Draft::Opposite { first } => match self.end(first, p) {
                Ok(_) => self.phase = Draft::Review { first, opposite: p },
                Err(err) => self.error = err,
            },
            Draft::Review { .. } => {}
        }
    }
    fn canvas(&mut self, ui: &mut egui::Ui, drawing: &VectorDrawing) {
        let (r, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::splat(1.)),
            Sense::click_and_drag(),
        );
        if self.fit {
            self.camera.fit(r, drawing);
            self.fit = false;
        }
        if response.dragged_by(PointerButton::Middle) {
            let delta = ui.input(|i| i.pointer.delta());
            self.camera.center[0] -= f64::from(delta.x) / self.camera.scale;
            self.camera.center[1] += f64::from(delta.y) / self.camera.scale;
        }
        let pointer = response.hover_pos().filter(|p| r.contains(*p));
        if let Some(p) = pointer {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0. {
                self.camera.zoom(r, p, scroll);
            }
        }
        let painter = ui.painter().with_clip_rect(r);
        painter.rect_filled(r, 0., Color32::from_rgb(24, 30, 35));
        self.camera.grid(r, &painter);
        let screen = |p| self.camera.screen(r, p);
        for line in &drawing.lines {
            painter.line_segment(
                [screen(line.start), screen(line.end)],
                Stroke::new(1.6, Color32::LIGHT_GRAY),
            );
        }
        for (p, text, _) in &drawing.labels {
            painter.text(
                screen(*p),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(14.),
                Color32::WHITE,
            );
        }
        let reference = match self.phase {
            Draft::First => [0.; 2],
            Draft::Opposite { first } | Draft::Review { first, .. } => first,
        };
        let target = pointer.map(|p| {
            let world = self.camera.world(r, p);
            if ui.input(|i| i.modifiers.alt) {
                return Target {
                    point: world,
                    label: "",
                };
            }
            snap(world, reference, drawing, 9. / self.camera.scale)
        });
        let corners = match self.phase {
            Draft::Review { first, opposite } => self.end(first, opposite).ok().map(|b| (first, b)),
            Draft::Opposite { first } => target.as_ref().map(|t| (first, t.point)),
            Draft::First => None,
        };
        if let Some((a, b)) = corners {
            let outline = Rect::from_two_pos(screen(a), screen(b));
            painter.rect_filled(outline, 0., ACCENT.gamma_multiply(0.14));
            painter.rect_stroke(
                outline,
                0.,
                Stroke::new(2., ACCENT),
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(screen(a), 3.5, ACCENT);
            painter.text(
                outline.center(),
                egui::Align2::CENTER_CENTER,
                format!("{:.3} × {:.3} m", (b[0] - a[0]).abs(), (b[1] - a[1]).abs()),
                egui::FontId::proportional(14.),
                Color32::WHITE,
            );
        }
        if let Some(t) = target
            && !matches!(self.phase, Draft::Review { .. })
        {
            let at = screen(t.point);
            painter.circle_stroke(
                at,
                5.,
                Stroke::new(1.5, if t.label.is_empty() { ACCENT } else { SNAP }),
            );
            if !t.label.is_empty() {
                painter.text(
                    at + egui::vec2(9., -9.),
                    egui::Align2::LEFT_BOTTOM,
                    t.label,
                    egui::FontId::proportional(13.),
                    SNAP,
                );
            }
            if response.clicked_by(PointerButton::Primary) {
                self.click(t.point);
            }
        }
        painter.text(
            r.left_bottom() + egui::vec2(10., -8.),
            egui::Align2::LEFT_BOTTOM,
            "Roda: zoom  ·  Botão do meio: mover  ·  Alt: suspender encaixe",
            egui::FontId::proportional(12.),
            Color32::GRAY,
        );
    }
}

impl StudioApp {
    pub(super) fn prepare_plan(&mut self) -> (String, String) {
        self.author = None;
        self.welcome_dismissed = true;
        let level = self.active_level.clone();
        let view = self
            .project
            .workspace
            .viewpoints
            .iter()
            .filter(|v| v.kind == ViewpointKind::FloorPlan && v.level_id.as_deref() == Some(&level))
            .min_by_key(|v| v.id != self.active_viewpoint)
            .map(|v| v.id.clone())
            .unwrap_or_else(|| {
                self.project.workspace.new_viewpoint(
                    "Planta de trabalho".into(),
                    ViewpointKind::FloorPlan,
                    Some(level.clone()),
                )
            });
        if self.active_viewpoint != view || self.preview_sheet {
            self.activate_viewpoint(&view);
        }
        self.cad.pull = None;
        self.cad.open = false;
        self.orbit_tool = false;
        self.drag_start = None;
        self.drag_end = None;
        self.rectangle = None;
        self.status = "Arraste com o botão do meio para mover. Use a roda para ampliar.".into();
        (level, view)
    }

    pub(super) fn begin_rectangle(&mut self) {
        let (level, view) = self.prepare_plan();
        let mut tool = RectangleTool::new(level, view);
        if let Some((id, cam)) = &self.plan_view
            && id == &tool.view
        {
            tool.camera = *cam;
            tool.fit = false;
        }
        self.rectangle = Some(tool);
    }
    pub(super) fn draw_rectangle_tool(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(tool) = &mut self.rectangle else {
            return false;
        };
        let Some(view_index) = self.project.workspace.viewpoints.iter().position(|v| {
            v.id == tool.view && v.id == self.active_viewpoint && tool.level == self.active_level
        }) else {
            self.rectangle = None;
            return false;
        };
        let mut close = false;
        let mut to_3d = false;
        let mut new_face = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(&self.project.workspace.viewpoints[view_index].title);
            ui.separator();
            ui.label(match tool.phase {
                Draft::First => "Clique no primeiro canto.",
                Draft::Opposite { .. } => {
                    "Clique no canto oposto para definir o sentido e o tamanho."
                }
                Draft::Review { .. } => "Confira as medidas e confirme a extrusão.",
            });
        });
        let measure_id = |name: &str| egui::Id::unique(("retangulo-medida", name));
        let editing_measure = ui.memory(|m| {
            m.focused().is_none_or(|id| {
                ["Largura", "Profundidade", "Altura"]
                    .iter()
                    .any(|name| id == measure_id(name))
            })
        });
        let enter = editing_measure && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let mut apply = false;
        if let Draft::Review { first, opposite } = tool.phase {
            ui.horizontal_wrapped(|ui| {
                for (name, field, hint) in [
                    (
                        "Largura",
                        &mut tool.width,
                        format!("{:.3}", (opposite[0] - first[0]).abs()),
                    ),
                    (
                        "Profundidade",
                        &mut tool.depth,
                        format!("{:.3}", (opposite[1] - first[1]).abs()),
                    ),
                    ("Altura", &mut tool.height, String::new()),
                ] {
                    ui.label(format!("{name} (m)"));
                    if ui
                        .add(
                            egui::TextEdit::singleline(field)
                                .id(measure_id(name))
                                .desired_width(70.)
                                .hint_text(hint),
                        )
                        .changed()
                    {
                        tool.error.clear();
                    }
                }
                apply = ui
                    .add(
                        egui::Button::new(egui::RichText::new("Extrudar").color(Color32::WHITE))
                            .fill(Color32::from_rgb(34, 105, 99)),
                    )
                    .clicked()
                    || enter;
                if ui
                    .button("Puxar em 3D")
                    .on_hover_text("Abrir a face plana e definir a extrusão com o mouse")
                    .clicked()
                {
                    match tool.pull_draft(&self.project) {
                        Ok(s) => new_face = Some(s),
                        Err(e) => tool.error = e,
                    }
                }
                if ui.button("Reposicionar canto").clicked() {
                    tool.width.clear();
                    tool.depth.clear();
                    tool.error.clear();
                    tool.phase = Draft::Opposite { first };
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if !matches!(tool.phase, Draft::First) && ui.button("Cancelar desenho").clicked() {
                tool.restart();
            }
            if ui.button("Ver em 3D").clicked() {
                to_3d = true;
                close = true;
            }
            if ui.button("Sair da ferramenta").clicked() {
                close = true;
            }
        });
        if escape {
            if matches!(tool.phase, Draft::First) {
                close = true;
            } else {
                tool.restart();
            }
            apply = false;
        }
        if apply {
            match tool.commit(&mut self.project, &mut self.cad) {
                Ok(msg) => self.status = msg,
                Err(err) => tool.error = err,
            }
        }
        if !tool.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &tool.error);
        }
        ui.separator();
        let drawing = documentation::render_viewpoint(
            &self.project,
            &self.project.workspace.viewpoints[view_index],
        );
        tool.canvas(ui, &drawing);
        self.plan_view = Some((tool.view.clone(), tool.camera));
        if let Some(s) = new_face {
            self.start_pull(Some(s));
            return true;
        }
        if close {
            self.rectangle = None;
        }
        if to_3d
            && let Some(id) = self
                .project
                .workspace
                .viewpoints
                .iter()
                .find(|v| v.kind == ViewpointKind::ThreeD)
                .map(|v| v.id.clone())
        {
            self.activate_viewpoint(&id);
            if let Some(s) = self.cad.solid(&self.project)
                && s.level_id == self.active_level
            {
                let outline = s.outline();
                if let Some(&first) = outline.first() {
                    let (mut lo, mut hi) = (first, first);
                    for p in outline {
                        for axis in 0..2 {
                            lo[axis] = lo[axis].min(p[axis]);
                            hi[axis] = hi[axis].max(p[axis]);
                        }
                    }
                    let level_z = self
                        .project
                        .levels
                        .iter()
                        .find(|l| l.id == s.level_id)
                        .map_or(0., |l| l.elevation_m);
                    let (bottom, top) = s.limits(level_z);
                    let camera = &mut self.project.workspace.camera;
                    camera.target = [
                        (lo[0] + hi[0]) / 2.,
                        (lo[1] + hi[1]) / 2.,
                        (top + bottom) / 2.,
                    ];
                    let diameter = (hi[0] - lo[0])
                        .hypot(hi[1] - lo[1])
                        .hypot(top - bottom)
                        .max(0.1);
                    camera.ortho_height_m = 1.5 * diameter;
                    camera.distance_m =
                        0.75 * diameter / (camera.fov_y_deg.to_radians() / 2.).sin();
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::tests::{button, click, frame};
    use civil_core::Element;
    use egui::{Event, Modifiers};

    #[test]
    fn only_the_active_rectangle_tool_receives_plan_clicks() {
        let ctx = egui::Context::default();
        let mut app = StudioApp::default();
        app.new_project();
        let view = app.active_viewpoint.clone();

        button(&ctx, &mut app, "Retângulo");
        click(&ctx, &mut app, Pos2::new(500., 360.));
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Retângulo com medidas");
        assert!(app.author.is_none());
        click(&ctx, &mut app, Pos2::new(520., 420.));
        click(&ctx, &mut app, Pos2::new(680., 530.));
        assert!(matches!(
            app.rectangle.as_ref().unwrap().phase,
            Draft::Review { .. }
        ));
        assert!(app.project.elements.is_empty());

        button(&ctx, &mut app, "Retângulo");
        assert!(app.rectangle.is_none());
        assert_eq!(app.active_viewpoint, view);
        click(&ctx, &mut app, Pos2::new(520., 420.));
        assert!(app.project.elements.is_empty());
        click(&ctx, &mut app, Pos2::new(680., 530.));
        let [Element::Sketch(face)] = app.project.elements.as_slice() else {
            panic!("O retângulo livre deve criar somente uma face");
        };
        assert_eq!(face.kind, civil_core::sketch::Kind::Face);
        assert_eq!(face.level_id, app.active_level);
    }

    #[test]
    fn clicks_snap_dimensions_and_document_history() {
        let mut app = StudioApp::default();
        let ctx = egui::Context::default();
        button(&ctx, &mut app, "Ferramentas");
        button(&ctx, &mut app, "Retângulo com medidas");
        // Mouse positions are within the blank plan, well outside the tool strip.
        click(&ctx, &mut app, Pos2::new(420., 485.));
        click(&ctx, &mut app, Pos2::new(620., 335.));
        let tool = app.rectangle.as_mut().unwrap();
        let Draft::Review { first, .. } = tool.phase else {
            panic!("O perfil deve aguardar confirmação")
        };
        assert!(app.project.elements.is_empty());
        for (name, value) in [("Largura", "4"), ("Profundidade", "3,00")] {
            frame(&ctx, &mut app, vec![]);
            let field = ctx
                .read_response(egui::Id::unique(("retangulo-medida", name)))
                .unwrap();
            click(&ctx, &mut app, field.rect.center());
            frame(&ctx, &mut app, vec![Event::Text(value.into())]);
        }
        app.rectangle.as_mut().unwrap().height = "-1".into();
        button(&ctx, &mut app, "Extrudar");
        assert!(app.project.elements.is_empty());
        assert!(app.rectangle.as_ref().unwrap().error.contains("Altura"));
        app.rectangle.as_mut().unwrap().height = "2,80".into();
        frame(&ctx, &mut app, vec![]);
        let depth = ctx
            .read_response(egui::Id::unique(("retangulo-medida", "Profundidade")))
            .unwrap();
        click(&ctx, &mut app, depth.rect.center());
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        let Element::Extrusion(a) = &app.project.elements[0] else {
            panic!()
        };
        assert_eq!(a.profile[0], first);
        assert!((a.profile[2][0] - first[0] - 4.).abs() < 1e-12);
        assert!((a.profile[2][1] - first[1] - 3.).abs() < 1e-12);
        assert_eq!(a.height_m, 2.8);
        let exact = a.profile[2];

        let output = frame(&ctx, &mut app, vec![]);
        let paint_rect = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(path) if path.fill == Color32::from_rgb(24, 30, 35) => {
                    Some(path.rect)
                }
                _ => None,
            })
            .unwrap();
        let vertex = app
            .rectangle
            .as_ref()
            .unwrap()
            .camera
            .screen(paint_rect, exact);
        click(&ctx, &mut app, vertex + egui::vec2(4., 3.));
        click(&ctx, &mut app, vertex + egui::vec2(65., -34.));
        button(&ctx, &mut app, "Extrudar");
        let Element::Extrusion(b) = &app.project.elements[1] else {
            panic!()
        };
        assert_eq!(b.profile[0], exact);
        button(&ctx, &mut app, "Desfazer");
        assert_eq!(app.project.elements.len(), 1);
        button(&ctx, &mut app, "Refazer");
        assert_eq!(app.project.elements.len(), 2);

        // A partially drawn rectangle must not taint the model or the saved document.
        click(&ctx, &mut app, vertex);
        frame(
            &ctx,
            &mut app,
            vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(matches!(
            app.rectangle.as_ref().unwrap().phase,
            Draft::First
        ));
        let expected = app.project.clone();
        let path = std::env::temp_dir().join(format!("civil-plan-{}.bim.json", std::process::id()));
        app.file_path = path.to_string_lossy().into_owned();
        app.save_project();
        app.new_project();
        app.open_from(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(app.project, expected);
        let mut cut = app.project.workspace.viewpoints[0].clone();
        cut.kind = ViewpointKind::Section;
        cut.camera.yaw_deg = 0.;
        cut.marker = [first[0], first[1] + 1.5, 0.];
        let section = documentation::render_viewpoint(&app.project, &cut);
        let (lo, hi) = section.bounds().unwrap();
        assert!((hi[0] - lo[0] - 4.).abs() < 1e-10);
        assert!((hi[1] - lo[1] - 2.8).abs() < 1e-10);
    }

    #[test]
    fn upper_story_is_isolated_and_view_centers_on_current_solid() {
        let mut app = StudioApp::default();
        app.add_story();
        let level = app.active_level.clone();
        assert_ne!(level, "P0");
        app.begin_rectangle();
        let tool = app.rectangle.as_mut().unwrap();
        tool.click([1000., 1000.]);
        tool.click([1004., 1003.]);
        tool.commit(&mut app.project, &mut app.cad).unwrap();
        let e = app.cad.solid(&app.project).unwrap();
        assert_eq!(e.level_id, level);
        assert_eq!(e.limits(3.), (3., 5.8));
        let lower = app
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.kind == ViewpointKind::FloorPlan && v.level_id.as_deref() == Some("P0"))
            .unwrap();
        assert!(
            documentation::render_viewpoint(&app.project, lower)
                .lines
                .is_empty()
        );
        let ctx = egui::Context::default();
        button(&ctx, &mut app, "Ver em 3D");
        assert!(app.rectangle.is_none());
        assert_eq!(app.project.workspace.camera.target, [1002., 1001.5, 4.4]);
    }

    #[test]
    fn quadrants_degenerate_measures_and_cursor_zoom() {
        let mut t = RectangleTool::new("L".into(), "V".into());
        t.width = "4,0".into();
        t.depth = "3".into();
        for sx in [-1., 1.] {
            for sy in [-1., 1.] {
                assert_eq!(
                    t.end([50., 70.], [50. + sx, 70. + sy]).unwrap(),
                    [50. + 4. * sx, 70. + 3. * sy]
                );
            }
        }
        for bad in ["", "0", "-1", "NaN", "inf", "1e40", "duas"] {
            assert!(length(bad, "L").is_err());
        }
        let d = VectorDrawing {
            labels: vec![],
            wall_contour_end: 0,
            images: Vec::new(),
            title: String::new(),
            lines: vec![],
        };
        assert_eq!(snap([2., 0.05], [0., 0.], &d, 0.1).label, "Eixo X");
        assert_eq!(snap([0.05, 2.], [0., 0.], &d, 0.1).label, "Eixo Y");
        let r = Rect::from_min_size(Pos2::new(50., 60.), Vec2::new(500., 400.));
        let at = Pos2::new(102., 220.);
        let p = t.camera.world(r, at);
        t.camera.zoom(r, at, 200.);
        assert!(t.camera.screen(r, p).distance(at) < 0.001);
        t.restart();
        t.click([1., 1.]);
        t.click([1., 5.]);
        assert!(matches!(t.phase, Draft::Opposite { .. }) && !t.error.is_empty());
    }
}
