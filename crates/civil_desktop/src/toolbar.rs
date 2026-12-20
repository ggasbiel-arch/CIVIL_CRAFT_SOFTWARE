use super::*;
use author::Mode;
use egui::{Align2, FontId, Key, Modifiers, RichText, Shape, StrokeKind};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Tool {
    Select,
    Line,
    Rect,
    Arc,
    Face,
    Wall,
    Pull,
}

pub(super) const TOOLS: [(Tool, &str, Key, &str); 7] = [
    (
        Tool::Select,
        "Selecionar",
        Key::V,
        "Escolher um elemento para editar (V)",
    ),
    (
        Tool::Line,
        "Linha",
        Key::L,
        "Ligar pontos com segmentos de reta (L)",
    ),
    (
        Tool::Rect,
        "Retângulo",
        Key::R,
        "Criar uma face clicando em dois cantos opostos (R)",
    ),
    (
        Tool::Arc,
        "Arco",
        Key::A,
        "Desenhar uma curva passando por três pontos (A)",
    ),
    (
        Tool::Face,
        "Face",
        Key::F,
        "Fechar um contorno para criar uma superfície (F)",
    ),
    (
        Tool::Wall,
        "Parede",
        Key::W,
        "Desenhar paredes no pavimento atual (W)",
    ),
    (
        Tool::Pull,
        "Puxar",
        Key::P,
        "Empurrar ou puxar uma face no modelo 3D (P)",
    ),
];

fn paint_icon(ui: &egui::Ui, center: Pos2, tool: Tool, ink: Color32) {
    paint_icon_on(ui.painter(), center, tool, ink);
}
pub(super) fn paint_icon_on(p: &egui::Painter, center: Pos2, tool: Tool, ink: Color32) {
    let fill = Color32::from_rgb(170, 212, 201);
    let at = |x, y| center + egui::vec2(x, y);
    let stroke = Stroke::new(1.8, ink);
    let line = |a, b| p.line_segment([a, b], stroke);
    let poly = |points, color| p.add(Shape::convex_polygon(points, color, stroke));
    match tool {
        Tool::Select => {
            p.add(Shape::line(
                vec![
                    at(-6., -9.),
                    at(8., 1.),
                    at(2., 2.),
                    at(5., 9.),
                    at(1., 10.),
                    at(-2., 3.),
                    at(-6., 7.),
                    at(-6., -9.),
                ],
                stroke,
            ));
        }
        Tool::Line => {
            let ends = [at(-9., 7.), at(9., -7.)];
            p.line_segment(ends, stroke);
            for end in ends {
                p.circle_filled(end, 2.5, ink);
            }
        }
        Tool::Rect => {
            p.rect_stroke(
                Rect::from_min_max(at(-10., -7.), at(10., 7.)),
                1.,
                stroke,
                StrokeKind::Inside,
            );
            for pt in [at(-10., -7.), at(10., 7.)] {
                p.circle_filled(pt, 2.2, ink);
            }
        }
        Tool::Arc => {
            let points: Vec<_> = (0..=20)
                .map(|i| {
                    let angle = std::f32::consts::PI * i as f32 / 20.;
                    at(10. * angle.cos(), 5. - 12. * angle.sin())
                })
                .collect();
            p.add(Shape::line(points, stroke));
            for pt in [at(-10., 5.), at(10., 5.)] {
                p.circle_filled(pt, 2., ink);
            }
        }
        Tool::Face => {
            poly(
                vec![
                    at(-10., 2.),
                    at(-2., -8.),
                    at(10., -4.),
                    at(8., 8.),
                    at(-7., 9.),
                ],
                fill,
            );
        }
        Tool::Wall => {
            poly(
                vec![at(-10., -2.), at(6., -9.), at(6., 3.), at(-10., 10.)],
                fill,
            );
            poly(
                vec![at(6., -9.), at(11., -6.), at(11., 5.), at(6., 3.)],
                Color32::from_rgb(118, 176, 161),
            );
            line(at(-10., -2.), at(-5., 1.));
            line(at(-5., 1.), at(11., -6.));
        }
        Tool::Pull => {
            poly(
                vec![at(-10., 5.), at(0., 0.), at(10., 5.), at(0., 10.)],
                fill,
            );
            line(at(0., 3.), at(0., -10.));
            p.add(Shape::line(
                vec![at(-4., -6.), at(0., -10.), at(4., -6.)],
                stroke,
            ));
        }
    }
}

fn tool_button(
    ui: &mut egui::Ui,
    tool: Tool,
    label: &str,
    hint: &str,
    active: bool,
) -> egui::Response {
    let (r, hit) = ui.allocate_exact_size(egui::vec2(75., 55.), Sense::click());
    hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, label));
    let ink = if active {
        Color32::from_rgb(12, 91, 79)
    } else {
        Color32::from_rgb(43, 65, 75)
    };
    if active || hit.hovered() || hit.has_focus() {
        ui.painter().rect_filled(
            r,
            6.,
            if active {
                Color32::from_rgb(212, 237, 228)
            } else {
                Color32::from_rgb(230, 237, 238)
            },
        );
    }
    if hit.has_focus() {
        ui.painter()
            .rect_stroke(r, 6., Stroke::new(1.5, ink), StrokeKind::Inside);
    }
    if active {
        let y = r.bottom() - 1.;
        ui.painter().line_segment(
            [Pos2::new(r.left() + 12., y), Pos2::new(r.right() - 12., y)],
            Stroke::new(2., ink),
        );
    }
    paint_icon(ui, r.center_top() + egui::vec2(0., 17.), tool, ink);
    ui.painter().text(
        r.center_bottom() - egui::vec2(0., 7.),
        Align2::CENTER_BOTTOM,
        label,
        FontId::proportional(13.),
        ink,
    );
    hit.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint)
}

impl StudioApp {
    fn selected_tool(&self) -> Option<Tool> {
        if self.cad.pull.is_some() {
            return Some(Tool::Pull);
        }
        if self.rectangle.is_some() || self.orbit_tool || self.cad.open || self.preview_sheet {
            return None;
        }
        match self.author.as_ref().map(|a| a.mode()) {
            None | Some(Mode::Select) => {
                let selectable =
                    self.author.is_some()
                        || self.project.workspace.viewpoints.iter().any(|v| {
                            v.id == self.active_viewpoint && v.kind == ViewpointKind::ThreeD
                        });
                selectable.then_some(Tool::Select)
            }
            Some(Mode::Line) => Some(Tool::Line),
            Some(Mode::Rect) => Some(Tool::Rect),
            Some(Mode::Arc) => Some(Tool::Arc),
            Some(Mode::Face) => Some(Tool::Face),
            Some(Mode::Kit(_)) => None,
            Some(_) => Some(Tool::Wall),
        }
    }

    pub(super) fn choose_tool(&mut self, tool: Tool) {
        if self.selected_tool() == Some(tool) {
            return;
        }
        self.welcome_dismissed = true;
        if tool == Tool::Pull {
            if self.rectangle.is_none() {
                self.switch_canvas(ViewpointKind::ThreeD);
            }
            self.activate_pull();
            return;
        }
        self.orbit_tool = false;
        if tool == Tool::Select
            && !self.preview_sheet
            && self
                .project
                .workspace
                .viewpoints
                .iter()
                .any(|v| v.id == self.active_viewpoint && v.kind == ViewpointKind::ThreeD)
        {
            self.cad.pull = None;
            self.status = "Clique no elemento que deseja editar.".into();
            self.cad.open = false;
            self.drag_start = None;
            self.drag_end = None;
            return;
        }
        self.begin_author(match tool {
            Tool::Select => Mode::Select,
            Tool::Line => Mode::Line,
            Tool::Rect => Mode::Rect,
            Tool::Arc => Mode::Arc,
            Tool::Face => Mode::Face,
            Tool::Wall => Mode::Wall,
            Tool::Pull => unreachable!(),
        });
    }

    fn toggle_orbit(&mut self) {
        self.switch_canvas(ViewpointKind::ThreeD);
        self.cad.pull = None;
        self.cad.open = false;
        self.orbit_tool = !self.orbit_tool;
        self.status = if self.orbit_tool {
            "Arraste para girar. Use Esc para voltar à seleção."
        } else {
            "Clique no elemento que deseja editar."
        }
        .into();
        self.drag_start = None;
        self.drag_end = None;
    }

    fn step_model_history(&mut self, forward: bool) {
        if (forward && !self.cad.history.can_redo()) || (!forward && !self.cad.history.can_undo()) {
            return;
        }
        if let Some(author) = &mut self.author {
            author.reset_after_history();
        }
        if let Some(tool) = &mut self.rectangle {
            tool.restart();
        }
        if self.cad.pull.is_some() {
            self.cad.pull = Some(Default::default());
        }
        self.wall_editor = None;
        self.toolbox.edit = None;
        self.cad.step(&mut self.project, forward);
        self.status = if forward {
            "Edição refeita."
        } else {
            "Edição desfeita."
        }
        .into();
    }

    fn tool_shortcuts(&mut self, ui: &mut egui::Ui) {
        if self.toolbox.open
            || self.toolbox.edit.is_some()
            || ui.ctx().egui_wants_keyboard_input()
            || self.pending_document.is_some()
            || egui::Popup::is_any_open(ui.ctx())
        {
            return;
        }
        let cmd = Modifiers::COMMAND;
        let cmd_shift = cmd | Modifiers::SHIFT;
        let pressed = |mods, key| ui.input_mut(|i| i.consume_key(mods, key));
        if pressed(cmd_shift, Key::S) {
            self.save_project_as();
        } else if pressed(cmd, Key::S) {
            self.save_project();
        } else if pressed(cmd, Key::O) {
            self.request_document(DocumentAction::Open);
        } else if pressed(cmd, Key::N) {
            self.request_document(DocumentAction::New);
        } else if pressed(cmd_shift, Key::Z) || pressed(cmd, Key::Y) {
            self.step_model_history(true);
        } else if pressed(cmd, Key::Z) {
            self.step_model_history(false);
        } else if ui.input(|i| i.modifiers.is_none()) {
            if pressed(Modifiers::NONE, Key::K) {
                self.toolbox.open = true;
            } else if pressed(Modifiers::NONE, Key::O)
                || (self.orbit_tool && pressed(Modifiers::NONE, Key::Escape))
            {
                self.toggle_orbit();
            } else if let Some((tool, ..)) = TOOLS
                .iter()
                .find(|(_, _, key, _)| pressed(Modifiers::NONE, *key))
            {
                self.choose_tool(*tool);
            }
        }
    }

    pub(super) fn top_bar(&mut self, root: &mut egui::Ui) {
        self.tool_shortcuts(root);
        egui::Panel::top("main_menus")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(250, 252, 251))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Civil Craft")
                            .strong()
                            .size(18.)
                            .color(Color32::from_rgb(19, 77, 72)),
                    );
                    ui.separator();
                    ui.menu_button("Arquivo", |ui| {
                        if ui.button("Novo projeto").clicked() {
                            ui.close();
                            self.request_document(DocumentAction::New);
                        }
                        if ui.button("Abrir projeto…").clicked() {
                            ui.close();
                            self.request_document(DocumentAction::Open);
                        }
                        if ui.button("Salvar projeto").clicked() {
                            ui.close();
                            self.save_project();
                        }
                        if ui.button("Salvar como…").clicked() {
                            ui.close();
                            self.save_project_as();
                        }
                        ui.separator();
                        if ui.button("Informações do projeto").clicked() {
                            self.project_info_open = true;
                            ui.close();
                        }
                    });
                    ui.menu_button("Ferramentas", |ui| {
                        if ui.button("Caixa de ferramentas    K").clicked() {
                            self.toolbox.open = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .button("Retângulo com medidas")
                            .on_hover_text("Definir largura, profundidade e altura do sólido")
                            .clicked()
                        {
                            self.begin_rectangle();
                            ui.close();
                        }
                        if ui
                            .button("Perfil por coordenadas")
                            .on_hover_text("Criar ou editar um sólido usando coordenadas")
                            .clicked()
                        {
                            self.switch_canvas(ViewpointKind::ThreeD);
                            self.author = None;
                            self.rectangle = None;
                            self.cad.pull = None;
                            self.orbit_tool = false;
                            self.cad.open = true;
                            ui.close();
                        }
                    });
                    ui.menu_button("Exibir", |ui| {
                        ui.checkbox(&mut self.navigator_visible, "Mostrar Navegador");
                        if ui
                            .checkbox(&mut self.show_markers, "Marcadores de vistas em 3D")
                            .changed()
                        {
                            self.drag_start = None;
                            self.drag_end = None;
                            self.selected_markers.clear();
                        }
                        if ui.button("Salvar vista atual").clicked() {
                            self.capture_saved_view();
                            ui.close();
                        }
                        if ui
                            .selectable_label(self.orbit_tool, "Girar modelo 3D")
                            .on_hover_text("Arraste para girar o modelo (O)")
                            .clicked()
                        {
                            self.toggle_orbit();
                            ui.close();
                        }
                        let is_3d = !self.preview_sheet
                            && self.project.workspace.viewpoints.iter().any(|v| {
                                v.id == self.active_viewpoint && v.kind == ViewpointKind::ThreeD
                            });
                        if is_3d {
                            if ui.button("Enquadrar modelo").clicked() {
                                self.frame_model();
                                ui.close();
                            }
                            ui.separator();
                            ui.label("Projeção em 3D");
                            let camera = &mut self.project.workspace.camera;
                            for mode in [
                                ProjectionMode::Orthographic,
                                ProjectionMode::Perspective,
                                ProjectionMode::TwoPoint,
                            ] {
                                if ui
                                    .selectable_value(&mut camera.projection, mode, mode.label())
                                    .clicked()
                                {
                                    if mode == ProjectionMode::TwoPoint {
                                        camera.pitch_deg = 0.;
                                    }
                                    ui.close();
                                }
                            }
                        } else if ui.button("Enquadrar desenho").clicked() {
                            if let Some(tool) = &mut self.rectangle {
                                tool.fit = true;
                            }
                            if let Some(author) = &mut self.author {
                                author.frame_drawing();
                            }
                            self.plan_view = None;
                            ui.close();
                        }
                    });
                    if ui.button("Ajuda").clicked() {
                        self.help_open = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let save = egui::Button::new(RichText::new("Salvar").color(Color32::WHITE))
                            .fill(Color32::from_rgb(21, 102, 90));
                        if ui
                            .add(save)
                            .on_hover_text("Salvar projeto (Ctrl+S)")
                            .clicked()
                        {
                            self.save_project();
                        }
                        if ui
                            .button("Abrir")
                            .on_hover_text("Abrir projeto (Ctrl+O)")
                            .clicked()
                        {
                            self.request_document(DocumentAction::Open);
                        }
                        ui.separator();
                        let title = std::path::Path::new(&self.file_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(|s| s.strip_suffix(".bim.json").unwrap_or(s))
                            .unwrap_or(&self.project.name);
                        if ui
                            .add(egui::Label::new(title).truncate().sense(Sense::click()))
                            .on_hover_text("Informações do projeto")
                            .clicked()
                        {
                            self.project_info_open = true;
                        }
                    });
                });
                ui.add_space(2.);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.;
                    for (tool, label, _, hint) in TOOLS {
                        if tool == Tool::Wall || tool == Tool::Pull {
                            ui.separator();
                        }
                        if tool_button(ui, tool, label, hint, self.selected_tool() == Some(tool))
                            .clicked()
                        {
                            self.choose_tool(tool);
                        }
                    }
                    ui.separator();
                    self.toolbox_button(ui);
                    ui.separator();
                    ui.vertical(|ui| {
                        for (label, forward, enabled) in [
                            ("Desfazer", false, self.cad.history.can_undo()),
                            ("Refazer", true, self.cad.history.can_redo()),
                        ] {
                            if ui
                                .add_enabled(enabled, egui::Button::new(label).small())
                                .clicked()
                            {
                                self.step_model_history(forward);
                            }
                        }
                    });
                });
            });
    }
}
