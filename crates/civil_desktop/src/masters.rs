use super::*;
use civil_core::masters::{MasterItem, MasterLayout};
impl StudioApp {
    pub(super) fn master_map(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Modelos de prancha")
            .default_open(false)
            .show(ui, |ui| {
                let w = &mut self.project.workspace;
                for m in &w.masters {
                    let label = if w.default_master.as_ref() == Some(&m.id) {
                        format!("{} · padrão", m.name)
                    } else {
                        m.name.clone()
                    };
                    if ui
                        .selectable_label(self.master_selection == m.id, label)
                        .clicked()
                    {
                        self.master_selection = m.id.clone();
                    }
                }
                if ui.button("Criar mestre").clicked() {
                    self.master_edit = Some(MasterLayout::blank(w.allocate_id("master")));
                }
                if let Some(m) = w.masters.iter().find(|m| m.id == self.master_selection) {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Editar mestre").clicked() {
                            self.master_edit = Some(m.clone());
                        }
                        if ui.button("Usar nas novas pranchas").clicked() {
                            w.default_master = Some(m.id.clone());
                        }
                        if let Some(s) = w.sheets.iter_mut().find(|s| s.id == self.selected_sheet)
                            && ui.button("Aplicar à prancha selecionada").clicked()
                        {
                            self.status = m
                                .fit_sheet(s)
                                .map(|_| "Prancha vinculada ao mestre.".into())
                                .unwrap_or_else(|e| e);
                        }
                    });
                }
                if w.default_master.is_some()
                    && ui.button("Usar A3 sem mestre nas novas pranchas").clicked()
                {
                    w.default_master = None;
                }
            });
    }
    pub(super) fn master_window(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.master_edit.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        egui::Window::new("Editar prancha-mestre")
            .open(&mut open)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.label("Nome");
                ui.text_edit_singleline(&mut m.name);
                ui.horizontal(|ui| {
                    ui.label("Papel (mm)");
                    ui.add(egui::DragValue::new(&mut m.width_mm).prefix("L "));
                    ui.add(egui::DragValue::new(&mut m.height_mm).prefix("A "));
                });
                ui.label("Itens em milímetros a partir do canto superior esquerdo");
                let mut remove = None;
                let point = |ui: &mut egui::Ui, p: &mut [f64; 2]| {
                    for (v, axis) in p.iter_mut().zip(["X ", "Y "]) {
                        ui.add(egui::DragValue::new(v).prefix(axis).speed(0.5));
                    }
                };
                for (i, item) in m.items.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        match item {
                            MasterItem::Text { at, size_pt, text } => {
                                ui.text_edit_singleline(text);
                                ui.horizontal(|ui| {
                                    point(ui, at);
                                    ui.add(egui::DragValue::new(size_pt).suffix(" pt"));
                                });
                            }
                            MasterItem::Line { start, end } => {
                                ui.horizontal(|ui| {
                                    ui.label("Início");
                                    point(ui, start);
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Fim");
                                    point(ui, end);
                                });
                            }
                        }
                        if ui.small_button("Remover item").clicked() {
                            remove = Some(i);
                        }
                        ui.separator();
                    });
                }
                if let Some(i) = remove {
                    m.items.remove(i);
                }
                ui.small("Campos do carimbo: {projeto}, {prancha}, {título}, {revisão}");
                ui.horizontal(|ui| {
                    if ui.button("Adicionar texto").clicked() {
                        m.items.push(MasterItem::Text {
                            at: [18., 16.],
                            size_pt: 10.,
                            text: "{prancha} · {título}".into(),
                        });
                    }
                    if ui.button("Adicionar linha").clicked() {
                        m.items.push(MasterItem::Line {
                            start: [12., 20.],
                            end: [m.width_mm - 12., 20.],
                        });
                    }
                });
                apply = ui.button("Aplicar e atualizar pranchas").clicked();
            });
        if apply {
            match self.project.workspace.set_master(m.clone()) {
                Ok(()) => {
                    self.master_selection = m.id;
                    self.status = "Mestre atualizado nas pranchas vinculadas.".into();
                    return;
                }
                Err(e) => self.status = e,
            }
        }
        if open {
            self.master_edit = Some(m);
        }
    }
}
