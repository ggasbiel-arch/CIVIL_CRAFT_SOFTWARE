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
impl StudioApp {
    pub(super) fn organizer_window(&mut self, ctx: &egui::Context) {
        if !self.organizer {
            return;
        }
        let mut open = true;
        egui::Window::new("Organizar documentação")
            .open(&mut open)
            .resizable(true)
            .default_width(610.)
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    cols[0].heading("Origem");
                    cols[1].heading("Destino");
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
                                ui.selectable_value(
                                    &mut self.selected_view,
                                    v.id.clone(),
                                    &v.title,
                                );
                            }
                        });
                    cols[1].label("Pranchas");
                    egui::ScrollArea::vertical()
                        .id_salt("dest-prancha")
                        .max_height(95.)
                        .show(&mut cols[1], |ui| {
                            for v in &w.sheets {
                                ui.selectable_value(
                                    &mut self.selected_sheet,
                                    v.id.clone(),
                                    format!("{} · {}", v.number, v.title),
                                );
                            }
                        });
                    cols[1].label("Conjuntos de publicação");
                    egui::ScrollArea::vertical()
                        .id_salt("dest-pub")
                        .max_height(95.)
                        .show(&mut cols[1], |ui| {
                            for v in &w.publisher_sets {
                                ui.selectable_value(
                                    &mut self.active_publisher,
                                    v.id.clone(),
                                    &v.title,
                                );
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Salvar ponto como vista").clicked()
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
                    if ui.button("Colocar vista na prancha").clicked() {
                        self.add_view_to_sheet();
                    }
                    if ui.button("Publicar vista no conjunto").clicked() {
                        self.append_publisher_item(PublishSource::SavedView);
                    }
                    if ui.button("Publicar prancha no conjunto").clicked() {
                        self.append_publisher_item(PublishSource::Sheet);
                    }
                });
                ui.separator();
                ui.label("Pasta ou subconjunto · use / para criar subpastas");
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
                });
            });
        self.organizer = open;
    }
}
