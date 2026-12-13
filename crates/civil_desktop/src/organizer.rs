use super::*;
use std::collections::BTreeMap;
#[derive(Default)]
struct Tree {
    items: Vec<(String, String)>,
    folders: BTreeMap<String, Tree>,
}
impl Tree {
    fn show(&self, ui: &mut egui::Ui, selected: &str) -> Option<String> {
        let mut pick = None;
        for (folder, children) in &self.folders {
            ui.push_id(folder, |ui| {
                egui::CollapsingHeader::new(folder)
                    .default_open(true)
                    .show(ui, |ui| {
                        if let Some(id) = children.show(ui, selected) {
                            pick = Some(id);
                        }
                    });
            });
        }
        for (id, title) in &self.items {
            if ui.selectable_label(selected == id, title).clicked() {
                pick = Some(id.clone());
            }
        }
        pick
    }
}
pub(super) fn tree(
    ui: &mut egui::Ui,
    items: Vec<(String, String)>,
    folders: &BTreeMap<String, String>,
    selected: &str,
) -> Option<String> {
    let mut root = Tree::default();
    for (id, title) in items {
        let mut node = &mut root;
        if let Some(path) = folders.get(&id) {
            for part in path.split('/').filter(|p| !p.is_empty()) {
                node = node.folders.entry(part.to_owned()).or_default();
            }
        }
        node.items.push((id, title));
    }
    root.show(ui, selected)
}
#[derive(Clone)]
enum Source {
    View(String),
    Sheet(String),
}
enum Destination {
    Sheet(String),
    Publish(String),
}
fn drag_item(
    ui: &mut egui::Ui,
    selected: &mut String,
    id: &str,
    title: &str,
    source: Source,
) -> egui::Response {
    let r = ui.add(egui::Button::selectable(selected == id, title).sense(Sense::click_and_drag()));
    if r.clicked() {
        *selected = id.to_owned();
    }
    r.dnd_set_drag_payload(source);
    r
}
impl StudioApp {
    fn organizer_drop(&mut self, source: Source, target: Destination) {
        match (source, target) {
            (Source::View(id), Destination::Sheet(sheet)) => {
                self.selected_view = id;
                self.selected_sheet = sheet;
                self.add_view_to_sheet();
            }
            (Source::View(id), Destination::Publish(set)) => {
                self.selected_view = id;
                self.active_publisher = set;
                self.append_publisher_item(PublishSource::SavedView);
            }
            (Source::Sheet(id), Destination::Publish(set)) => {
                self.selected_sheet = id;
                self.active_publisher = set;
                self.append_publisher_item(PublishSource::Sheet);
            }
            (Source::Sheet(_), Destination::Sheet(_)) => {}
        }
    }
    pub(super) fn organizer_window(&mut self, ctx: &egui::Context) {
        if !self.organizer {
            return;
        }
        let mut open = true;
        egui::Window::new("Organizador do projeto")
            .open(&mut open)
            .resizable(true)
            .default_width(610.)
            .show(ctx, |ui| {
                ui.label("Arraste uma vista para uma prancha ou um conjunto. Você também pode selecionar os itens e usar os botões."); let mut drop = None;
                ui.columns(2, |cols| {
                    cols[0].heading("Escolher conteúdo");
                    cols[1].heading("Adicionar a");
                    let w = &self.project.workspace;
                    cols[0].label("Pontos de vista");
                    egui::ScrollArea::vertical()
                        .id_salt("orig-vp")
                        .max_height(95.)
                        .show(&mut cols[0], |ui| {
                            for v in &w.viewpoints {
                                ui.selectable_value(&mut self.org_point, v.id.clone(), &v.title);
                            }
                        });
                    cols[0].label("Vistas salvas");
                    egui::ScrollArea::vertical()
                        .id_salt("orig-vista")
                        .max_height(125.)
                        .show(&mut cols[0], |ui| {
                            for v in &w.saved_views {
                                drag_item(
                                    ui,
                                    &mut self.selected_view,
                                    &v.id,
                                    &v.title,
                                    Source::View(v.id.clone()),
                                )
                                .on_hover_text(
                                    "Arraste para uma prancha ou um conjunto de publicação.",
                                );
                            }
                        });
                    cols[1].label("Pranchas");
                    egui::ScrollArea::vertical()
                        .id_salt("dest-prancha")
                        .max_height(95.)
                        .show(&mut cols[1], |ui| {
                            for v in &w.sheets {
                                let r = drag_item(
                                    ui,
                                    &mut self.selected_sheet,
                                    &v.id,
                                    &format!("{} · {}", v.number, v.title),
                                    Source::Sheet(v.id.clone()),
                                );
                                if let Some(payload) = r.dnd_release_payload::<Source>()
                                    && let Source::View(_) = payload.as_ref()
                                {
                                    drop = Some((
                                        (*payload).clone(),
                                        Destination::Sheet(v.id.clone()),
                                    ));
                                }
                            }
                        });
                    cols[1].label("Conjuntos de publicação");
                    egui::ScrollArea::vertical()
                        .id_salt("dest-pub")
                        .max_height(95.)
                        .show(&mut cols[1], |ui| {
                            for v in &w.publisher_sets {
                                let r = ui.selectable_value(
                                    &mut self.active_publisher,
                                    v.id.clone(),
                                    &v.title,
                                );
                                if let Some(payload) = r.dnd_release_payload::<Source>() {
                                    drop = Some((
                                        (*payload).clone(),
                                        Destination::Publish(v.id.clone()),
                                    ));
                                }
                            }
                        });
                });
                if let Some((source, target)) = drop {
                    self.organizer_drop(source, target);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.org_point.is_empty(), egui::Button::new("Salvar como vista")).clicked()
                        && let Some(v) = self
                            .project
                            .workspace
                            .viewpoints
                            .iter()
                            .find(|v| v.id == self.org_point)
                            .cloned()
                        && let Ok(id) = self.project.workspace.save_view(&v.id, v.title, v.camera)
                    {
                        self.selected_view = id;
                    }
                    if ui.add_enabled(!self.selected_view.is_empty() && !self.selected_sheet.is_empty(),egui::Button::new("Inserir vista na prancha")).clicked() {
                        self.add_view_to_sheet();
                    }
                    if ui.add_enabled(!self.selected_view.is_empty() && !self.active_publisher.is_empty(),egui::Button::new("Incluir vista no conjunto")).clicked() {
                        self.append_publisher_item(PublishSource::SavedView);
                    }
                    if ui.add_enabled(!self.selected_sheet.is_empty() && !self.active_publisher.is_empty(),egui::Button::new("Incluir prancha no conjunto")).clicked() {
                        self.append_publisher_item(PublishSource::Sheet);
                    }
                });
                ui.separator();
                ui.collapsing("Organizar em pastas", |ui| { ui.label("Nome da pasta");
                ui.text_edit_singleline(&mut self.folder_path);
                ui.horizontal_wrapped(|ui| {
                    for (label, id) in [
                        ("Mover vista", &self.selected_view),
                        ("Mover prancha", &self.selected_sheet),
                    ] {
                        if ui
                            .add_enabled(!id.is_empty(), egui::Button::new(label))
                            .clicked()
                        {
                            let path = self
                                .folder_path
                                .split('/')
                                .map(str::trim)
                                .filter(|v| !v.is_empty())
                                .take(12)
                                .collect::<Vec<_>>()
                                .join("/");
                            if path.is_empty() {
                                self.project.workspace.folders.remove(id);
                            } else {
                                self.project.workspace.folders.insert(id.clone(), path);
                            }
                        }
                    }
                    if ui
                        .button("Vincular pasta ao tipo de ponto")
                        .on_hover_text(
                            "Cria vistas para os pontos atuais e futuros da categoria selecionada",
                        )
                        .clicked()
                        && let Some(v) = self
                            .project
                            .workspace
                            .viewpoints
                            .iter()
                            .find(|v| v.id == self.org_point)
                    {
                        self.status = self
                            .project
                            .workspace
                            .link_folder(v.kind, self.folder_path.trim())
                            .map(|_| "Pasta de vistas vinculada.".into())
                            .unwrap_or_else(|e| e);
                    }
                }); });
            });
        self.organizer = open;
    }
}
#[derive(Default)]
pub(super) struct Preview {
    key: String,
    scale: f32,
    pan: Vec2,
}
impl StudioApp {
    pub(super) fn navigator_preview(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Miniatura da vista").show(ui, |ui| self.draw_preview(ui));
    }
    fn draw_preview(&mut self, ui: &mut egui::Ui) {
        let Some(v) = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.active_viewpoint)
        else {
            return;
        };
        let segments: Vec<[[f64; 2]; 2]> = if v.kind == ViewpointKind::ThreeD {
            let camera = &self.project.workspace.camera;
            documentation::model_wireframe(&self.project)
                .iter()
                .filter_map(|e| {
                    Some([
                        camera.project(e.start, 400., 240.)?,
                        camera.project(e.end, 400., 240.)?,
                    ])
                })
                .collect()
        } else {
            documentation::render_viewpoint(&self.project, v)
                .lines
                .into_iter()
                .map(|e| [[e.start[0], -e.start[1]], [e.end[0], -e.end[1]]])
                .collect()
        };
        let (rect, r) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().max(80.), 136.),
            Sense::click_and_drag(),
        );
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 2., Color32::from_rgb(33, 41, 48));
        let preview = &mut self.nav_preview;
        if preview.key != v.id || r.double_clicked() {
            preview.key = v.id.clone();
            preview.scale = 1.;
            preview.pan = Vec2::ZERO;
        }
        if r.dragged() {
            preview.pan += ui.input(|i| i.pointer.delta());
        }
        if r.hovered() {
            let old = preview.scale;
            preview.scale = (old
                * (ui.input(|i| i.smooth_scroll_delta.y) * 0.005)
                    .clamp(-2., 2.)
                    .exp())
            .clamp(0.15, 30.);
            if let Some(pos) = r.hover_pos() {
                let cursor = pos - rect.center();
                preview.pan = cursor - (cursor - preview.pan) * (preview.scale / old);
            }
        }
        if let Some(first) = segments.first() {
            let mut low = first[0];
            let mut high = low;
            for p in segments.iter().flatten() {
                for i in 0..2 {
                    low[i] = low[i].min(p[i]);
                    high[i] = high[i].max(p[i]);
                }
            }
            let k = (f64::from(rect.width() - 12.) / (high[0] - low[0]).max(0.001))
                .min(f64::from(rect.height() - 12.) / (high[1] - low[1]).max(0.001))
                * f64::from(preview.scale);
            let screen = |p: [f64; 2]| {
                rect.center()
                    + preview.pan
                    + egui::vec2(
                        ((p[0] - (low[0] + high[0]) / 2.) * k) as f32,
                        ((p[1] - (low[1] + high[1]) / 2.) * k) as f32,
                    )
            };
            for [a, b] in segments {
                painter.line_segment([screen(a), screen(b)], Stroke::new(1., Color32::LIGHT_GRAY));
            }
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Vista sem geometria",
                egui::FontId::proportional(12.),
                Color32::LIGHT_GRAY,
            );
        }
        r.on_hover_text("Arraste para deslocar a prévia, use a roda para ampliar ou dê dois cliques para enquadrar.");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_saved_view_to_sheet_and_sheet_to_publisher() {
        let mut app = StudioApp::default();
        let view = app
            .project
            .workspace
            .save_view(
                &app.active_viewpoint,
                "Origem do teste".into(),
                app.project.workspace.camera.clone(),
            )
            .unwrap();
        app.sheet_number = "A-07".into();
        app.sheet_name = "Folha do teste".into();
        app.add_sheet();
        app.publisher_name = "Publicação do teste".into();
        app.add_publisher();
        app.organizer = true;
        let ctx = egui::Context::default();
        let frame = |app: &mut StudioApp, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1450., 940.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        ui.label("Modelo");
                    });
                    app.organizer_window(ui.ctx());
                },
            );
            output.textures_delta.clear();
            output
        };
        let find = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Item ausente: {label}"))
        };
        let drag = |app: &mut StudioApp, from: &str, to: &str| {
            frame(app, vec![]);
            let out = frame(app, vec![]);
            let a = find(&out, from);
            let b = find(&out, to);
            let event = |pos, pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            frame(app, vec![egui::Event::PointerMoved(a), event(a, true)]);
            frame(app, vec![egui::Event::PointerMoved(a + egui::vec2(8., 0.))]);
            frame(app, vec![egui::Event::PointerMoved(b)]);
            frame(app, vec![event(b, false)]);
        };
        drag(&mut app, "Origem do teste", "A-07 · Folha do teste");
        assert_eq!(
            app.project.workspace.sheets[0].placements[0].saved_view_id,
            view
        );
        drag(&mut app, "A-07 · Folha do teste", "Publicação do teste");
        assert_eq!(
            app.project.workspace.publisher_sets[0].items[0].source,
            PublishSource::Sheet
        );
        app.project.validate().unwrap();
    }
}
