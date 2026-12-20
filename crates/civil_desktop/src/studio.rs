use super::*;
use civil_core::navigation::ViewpointKind::{FloorPlan, ThreeD};

pub(super) fn theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.global_style_mut(|s| {
        s.visuals = egui::Visuals::light();
        s.visuals.panel_fill = Color32::from_rgb(246, 248, 249);
        s.visuals.window_fill = Color32::from_rgb(249, 251, 251);
        s.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(33, 52, 64);
        s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(228, 235, 237);
        s.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(41, 63, 74);
        s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(209, 230, 226);
        s.visuals.widgets.hovered.bg_fill = Color32::from_rgb(212, 232, 231);
        s.visuals.selection.bg_fill = Color32::from_rgb(188, 226, 218);
        s.visuals.selection.stroke = Stroke::new(1.5, Color32::from_rgb(14, 76, 72));
        s.spacing.button_padding = egui::vec2(8., 5.);
        s.spacing.item_spacing = egui::vec2(7., 5.);
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
    });
}

impl StudioApp {
    pub(super) fn switch_canvas(&mut self, kind: ViewpointKind) {
        let view = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| {
                v.kind == kind
                    && (kind != FloorPlan || v.level_id.as_deref() == Some(&self.active_level))
            })
            .map(|v| v.id.clone())
            .unwrap_or_else(|| {
                let level = (kind == FloorPlan).then(|| self.active_level.clone());
                self.project
                    .workspace
                    .new_viewpoint(kind.label().into(), kind, level)
            });
        if self.active_viewpoint != view || self.preview_sheet {
            self.activate_viewpoint(&view);
            self.rectangle = None;
            self.orbit_tool = false;
            if kind == ThreeD {
                self.frame_model();
            }
        }
    }

    pub(super) fn frame_model(&mut self) {
        let edges = documentation::model_wireframe(&self.project);
        let mut points = edges.iter().flat_map(|e| [e.start, e.end]);
        let Some(first) = points.next() else {
            self.project.workspace.camera = Camera::default();
            return;
        };
        let (mut lo, mut hi) = (first, first);
        for p in points {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        let radius = (0..3)
            .map(|i| (hi[i] - lo[i]).powi(2))
            .sum::<f64>()
            .sqrt()
            .max(1.)
            * 0.5;
        let c = &mut self.project.workspace.camera;
        c.target = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
        c.distance_m = radius * 1.35 / (0.5 * c.fov_y_deg.to_radians()).sin();
        c.ortho_height_m = radius * 2.7;
    }

    pub(super) fn canvas_header(&mut self, ui: &mut egui::Ui) {
        let active = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.active_viewpoint);
        let current = active.map(|v| v.kind);
        let label = if self.preview_sheet {
            "Prancha".to_owned()
        } else if current == Some(FloorPlan) {
            self.project
                .levels
                .iter()
                .find(|l| l.id == self.active_level)
                .map(|l| l.name.clone())
                .unwrap_or_default()
        } else if current == Some(ThreeD) {
            self.project.workspace.camera.projection.label().to_string()
        } else {
            active.map(|v| v.title.clone()).unwrap_or_default()
        };
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in [(FloorPlan, "Planta"), (ThreeD, "Modelo 3D")] {
                if ui
                    .selectable_label(!self.preview_sheet && current == Some(kind), name)
                    .clicked()
                {
                    self.switch_canvas(kind);
                }
            }
            ui.separator();
            ui.label(label);
            if !self.navigator_visible && ui.button("Mostrar Navegador").clicked() {
                self.navigator_visible = true;
            }
            if !self.preview_sheet && current == Some(ThreeD) {
                if let Some(tool) = &self.cad.pull {
                    let surface = tool.draft.is_some()
                        || self.project.elements.iter().any(|e| match e {
                            civil_core::Element::Extrusion(_) => true,
                            civil_core::Element::Sketch(s) => {
                                s.kind == civil_core::sketch::Kind::Face
                            }
                            _ => false,
                        });
                    if !surface {
                        ui.label("Crie uma face para puxar.");
                        if ui.button("Desenhar retângulo").clicked() {
                            self.begin_author(author::Mode::Rect);
                        }
                    } else if tool.motion.is_none() {
                        ui.label("Clique na face que deseja puxar.");
                    }
                } else if let Some(id) = &self.cad.picked
                    && let Some(element) = self.project.elements.iter().find(|e| e.id() == id)
                {
                    ui.separator();
                    match element {
                        civil_core::Element::Part(p) => {
                            ui.strong(p.tool.name());
                            if ui.button("Editar elemento").clicked() {
                                self.toolbox.edit = Some(p.clone());
                            }
                        }
                        civil_core::Element::Wall(w) => {
                            if ui.button("Editar parede").clicked() {
                                self.wall_editor = Some(w.clone());
                            }
                        }
                        civil_core::Element::Extrusion(_) => {
                            if ui.button("Editar sólido").clicked() {
                                self.cad.open = true;
                            }
                        }
                        civil_core::Element::Sketch(s)
                            if s.kind == civil_core::sketch::Kind::Face =>
                        {
                            if ui.button("Puxar face").clicked() {
                                self.activate_pull();
                            }
                        }
                        _ => {
                            ui.label("Elemento selecionado");
                        }
                    }
                }
            }
        });
    }

    pub(super) fn flat_viewport(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        response: &egui::Response,
        painter: &egui::Painter,
        kind: ViewpointKind,
    ) {
        let Some(view) = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.active_viewpoint)
        else {
            return;
        };
        let drawing = documentation::render_viewpoint(&self.project, view);
        if self.plan_view.as_ref().is_none_or(|(id, _)| id != &view.id) || response.double_clicked()
        {
            let mut camera = plan::PlanView {
                center: [0.; 2],
                scale: 50.,
            };
            camera.fit(rect, &drawing);
            self.plan_view = Some((view.id.clone(), camera));
        }
        let camera = &mut self.plan_view.as_mut().unwrap().1;
        if response.dragged_by(PointerButton::Middle) {
            let delta = ui.input(|i| i.pointer.delta());
            camera.center[0] -= f64::from(delta.x) / camera.scale;
            camera.center[1] += f64::from(delta.y) / camera.scale;
        }
        if let Some(pos) = response.hover_pos() {
            camera.zoom(rect, pos, ui.input(|i| i.smooth_scroll_delta.y));
        }
        if kind == FloorPlan {
            camera.grid(rect, painter);
        }
        self.toolbox
            .paint_images(&self.project, &drawing, painter, |a| camera.screen(rect, a));
        for (p, text, _) in &drawing.labels {
            painter.text(
                camera.screen(rect, *p),
                egui::Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(14.),
                Color32::WHITE,
            );
        }
        for edge in drawing.lines {
            painter.line_segment(
                [
                    camera.screen(rect, edge.start),
                    camera.screen(rect, edge.end),
                ],
                Stroke::new(1.6, Color32::from_rgb(213, 227, 231)),
            );
        }
    }

    pub(super) fn welcome(&mut self, ui: &mut egui::Ui, canvas: Rect) {
        if self.welcome_dismissed
            || !self.project.elements.is_empty()
            || self.orbit_tool
            || self.cad.pull.is_some()
            || self.cad.open
            || canvas.width() < 320.
            || canvas.height() < 240.
        {
            return;
        }
        let width = canvas.width().min(490.) - 28.;
        let position = canvas.center() - egui::vec2(width * 0.5, 85.);
        let mut overlay = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("start_drawing")
                .max_rect(Rect::from_min_size(position, egui::vec2(width, 180.)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        egui::Frame::new()
            .fill(Color32::from_rgb(241, 247, 246))
            .corner_radius(12)
            .inner_margin(18)
            .show(&mut overlay, |ui| {
                ui.set_width(width - 36.);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("O que você quer desenhar?")
                            .strong()
                            .size(18.)
                            .color(Color32::from_rgb(28, 52, 63)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text("Ocultar sugestões")
                            .clicked()
                        {
                            self.welcome_dismissed = true;
                        }
                    });
                });
                ui.add_space(6.);
                ui.columns(3, |cols| {
                    for (col, (mode, label)) in cols.iter_mut().zip([
                        (author::Mode::Wall, "Parede"),
                        (author::Mode::Rect, "Retângulo"),
                        (author::Mode::Line, "Linha"),
                    ]) {
                        let width = col.available_width();
                        let (r, hit) =
                            col.allocate_exact_size(egui::vec2(width, 74.), Sense::click());
                        hit.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, label)
                        });
                        let p = col.painter();
                        let ink = Color32::from_rgb(19, 92, 84);
                        p.rect_filled(
                            r,
                            6.,
                            if hit.hovered() {
                                Color32::from_rgb(198, 229, 219)
                            } else {
                                Color32::from_rgb(221, 237, 231)
                            },
                        );
                        let c = r.center_top() + egui::vec2(0., 27.);
                        let at = |x, y| c + egui::vec2(x, y);
                        let poly = |points: Vec<Pos2>, rgb| {
                            p.add(egui::Shape::convex_polygon(
                                points,
                                rgb,
                                Stroke::new(1.5, ink),
                            ))
                        };
                        match mode {
                            author::Mode::Wall => {
                                poly(
                                    vec![at(-18., -1.), at(11., -13.), at(11., 4.), at(-18., 16.)],
                                    Color32::from_rgb(132, 189, 173),
                                );
                                poly(
                                    vec![at(11., -13.), at(18., -10.), at(18., 7.), at(11., 4.)],
                                    Color32::from_rgb(97, 156, 142),
                                );
                                poly(
                                    vec![at(-18., -1.), at(11., -13.), at(18., -10.), at(-11., 2.)],
                                    Color32::from_rgb(199, 228, 214),
                                );
                            }
                            author::Mode::Rect => {
                                poly(
                                    vec![at(-22., 1.), at(4., -11.), at(23., -2.), at(-3., 11.)],
                                    Color32::from_rgb(156, 203, 184),
                                );
                            }
                            _ => {
                                let ends = [at(-18., 10.), at(18., -10.)];
                                p.line_segment(ends, Stroke::new(2., ink));
                                for pt in ends {
                                    p.circle_filled(pt, 3., ink);
                                }
                            }
                        }
                        p.text(
                            r.center_bottom() - egui::vec2(0., 8.),
                            egui::Align2::CENTER_BOTTOM,
                            label,
                            egui::FontId::proportional(14.),
                            ink,
                        );
                        if hit
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.begin_author(mode);
                        }
                    }
                });
            });
    }

    pub(super) fn show_guide(&mut self, ctx: &egui::Context) {
        egui::Window::new("Guia de uso").open(&mut self.help_open).default_width(415.).show(ctx,|ui|{
            for (title,body) in [
                ("Caixa de ferramentas","Pressione K ou clique em Ver todas. Escolha um grupo ou procure pelo nome. Em Configurar, ajuste as próximas peças. Para mudar uma peça já desenhada, use Selecionar e clique duas vezes nela."),
                ("Inserir portas e janelas","Em Aberturas, escolha Porta ou Janela e clique sobre uma parede. Para alterar a abertura, use Editar parede e abra Aberturas. Confira o resultado em Modelo 3D."),
                ("Concluir um percurso","Marque os pontos do caminho e pressione Enter. Para uma zona ou trama, marque três ou mais pontos e clique no primeiro para fechar."),
                ("Criar uma vista","Em Vistas, escolha Corte, Elevação ou Câmera. Marque os dois pontos e use Abrir vista. O Navegador mantém o acesso à vista."),
                ("Desenhar em planta","Escolha Retângulo e clique em dois cantos opostos. Para desenhar uma parede, escolha Parede e marque o início e o fim."),
                ("Dar volume a uma face","Crie uma face fechada. Escolha Puxar, clique na face, mova o mouse e clique novamente. Você também pode digitar a distância em metros e confirmar com Enter."),
                ("Encontrar o desenho","Use Planta e Modelo 3D acima da área de desenho. No 3D, arraste com o botão direito para girar. Use a roda para aproximar e o botão do meio para deslocar."),
                ("Editar uma parede","Escolha Selecionar e clique na parede em planta ou em 3D. Abra Editar parede para ajustar a altura, a espessura e as aberturas. Use Aplicar alterações para confirmar."),
                ("Desenhar com medidas","Use Ferramentas → Retângulo com medidas para definir largura, profundidade e altura. Para indicar pontos por coordenadas, abra Medidas e plano de desenho."),
                ("Montar uma prancha","Salve uma vista do modelo. Crie uma prancha e use o Organizador para arrastar a vista até ela. Confira a prévia antes de exportar o PDF."),
                ("Atalhos","V seleciona, L desenha linhas, R cria um retângulo, A desenha um arco, F cria uma face, W desenha paredes e P puxa uma face. Ctrl+Z desfaz. Ctrl+Y refaz. Esc encerra o traçado."),
            ] {
                egui::CollapsingHeader::new(title).default_open(title=="Desenhar em planta").show(ui,|ui|{ui.label(body);});
            }
        });
    }
}
