use super::*;

fn section_button(
    ui: &mut egui::Ui,
    tab: NavigatorTab,
    active: bool,
    title: &str,
    width: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 32.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, title)
    });
    let v = ui.style().interact_selectable(&response, active);
    let color = if active {
        ui.visuals().selection.stroke.color
    } else {
        v.fg_stroke.color
    };
    let p = ui.painter();
    p.rect_filled(
        rect,
        6.,
        if active {
            ui.visuals().selection.bg_fill
        } else {
            v.weak_bg_fill
        },
    );
    let at = |x, y| rect.left_center() + egui::vec2(8. + x, y);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], Stroke::new(1.5, color))
    };
    let outline = |coords: &[(f32, f32)]| {
        for pts in coords.windows(2) {
            line(pts[0], pts[1]);
        }
    };
    match tab {
        NavigatorTab::ProjectMap => {
            outline(&[
                (0., 0.),
                (7., -6.),
                (14., 0.),
                (12., 0.),
                (12., 6.),
                (2., 6.),
                (2., 0.),
            ]);
        }
        NavigatorTab::SavedViews => {
            outline(&[
                (0., 0.),
                (4., -4.),
                (10., -4.),
                (14., 0.),
                (10., 4.),
                (4., 4.),
                (0., 0.),
            ]);
            p.circle_filled(at(7., 0.), 2., color);
        }
        NavigatorTab::Layouts => {
            outline(&[(1., -5.), (13., -5.), (13., 5.), (1., 5.), (1., -5.)]);
            line((3., 2.), (11., 2.));
        }
        NavigatorTab::Publisher => {
            outline(&[(1., 1.), (1., 6.), (13., 6.), (13., 1.)]);
            line((7., 2.), (7., -6.));
            outline(&[(3., -2.), (7., -6.), (11., -2.)]);
        }
    }
    p.text(
        at(21., 0.),
        egui::Align2::LEFT_CENTER,
        title,
        egui::TextStyle::Button.resolve(ui.style()),
        color,
    );
    response.clicked()
}

impl StudioApp {
    pub(super) fn navigator(&mut self, root: &mut egui::Ui) {
        egui::Panel::left("navigator")
            .resizable(true)
            .default_size(250.)
            .size_range(206.0..=410.0)
            .show(root, |ui| {
                ui.add_space(5.);
                ui.strong("Navegador");
                let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                for row in [
                    [
                        (NavigatorTab::ProjectMap, "Projeto"),
                        (NavigatorTab::SavedViews, "Vistas"),
                    ],
                    [
                        (NavigatorTab::Layouts, "Pranchas"),
                        (NavigatorTab::Publisher, "Publicar"),
                    ],
                ] {
                    ui.horizontal(|ui| {
                        for (tab, title) in row {
                            if section_button(ui, tab, self.tab == tab, title, width) {
                                self.tab = tab;
                                self.nav_query.clear();
                            }
                        }
                    });
                }
                self.search_navigator(ui);
                if !self.nav_query.trim().is_empty() {
                    return;
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt(("navigator-scroll", self.tab as u8))
                    .show(ui, |ui| {
                        match self.tab {
                            NavigatorTab::ProjectMap => self.project_map(ui),
                            NavigatorTab::SavedViews => self.saved_views_map(ui),
                            NavigatorTab::Layouts => self.sheet_map(ui),
                            NavigatorTab::Publisher => self.publisher_map(ui),
                        }
                        ui.separator();
                        if self.tab == NavigatorTab::ProjectMap {
                            self.navigator_preview(ui);
                        }
                        if ui
                            .button("Abrir organizador")
                            .on_hover_text("Organize vistas, pranchas e publicações lado a lado.")
                            .clicked()
                        {
                            self.organizer = true;
                            self.org_point = self.active_viewpoint.clone();
                        }
                    });
            });
    }

    fn project_map(&mut self, ui: &mut egui::Ui) {
        ui.strong("Plantas por pavimento");
        let grouped = !self.project.level_buildings.is_empty();
        let mut groups = std::collections::BTreeMap::new();
        let levels = self
            .project
            .levels
            .iter()
            .map(|l| {
                let building = self.project.level_buildings.get(&l.id);
                let base = building
                    .and_then(|name| self.project.buildings.get(name))
                    .copied()
                    .unwrap_or_default();
                if grouped {
                    groups.insert(
                        l.id.clone(),
                        building.cloned().unwrap_or_else(|| "Níveis globais".into()),
                    );
                }
                (
                    l.id.clone(),
                    format!("{}   ·   {:.2} m", l.name, l.elevation_m - base),
                )
            })
            .collect();
        let on_plan = !self.preview_sheet
            && self
                .project
                .workspace
                .viewpoints
                .iter()
                .any(|v| v.id == self.active_viewpoint && v.kind == ViewpointKind::FloorPlan);
        if let Some(id) = organizer::tree(
            ui,
            levels,
            &groups,
            if on_plan { &self.active_level } else { "" },
        ) {
            self.active_level = id;
            self.switch_canvas(ViewpointKind::FloorPlan);
        }
        ui.collapsing("Adicionar pavimento", |ui| {
            ui.label("Nome");
            ui.text_edit_singleline(&mut self.story_name);
            ui.horizontal(|ui| {
                ui.label("Altura do nível");
                ui.add(
                    egui::DragValue::new(&mut self.story_elevation)
                        .suffix(" m")
                        .speed(0.1),
                );
            });
            self.building_controls(ui);
            if ui.button("Criar e abrir planta").clicked() {
                let n = self.project.levels.len();
                self.add_story();
                if self.project.levels.len() > n {
                    self.switch_canvas(ViewpointKind::FloorPlan);
                }
            }
        });
        ui.separator();
        ui.strong("Outras vistas");
        let mut seen = std::collections::HashSet::new();
        let views = self
            .project
            .workspace
            .viewpoints
            .iter()
            .filter(|v| {
                v.kind != ViewpointKind::FloorPlan
                    || v.level_id.as_ref().is_none_or(|l| !seen.insert(l.clone()))
            })
            .map(|v| (v.id.clone(), v.title.clone()))
            .collect();
        if let Some(id) = organizer::tree(
            ui,
            views,
            &Default::default(),
            if self.preview_sheet {
                ""
            } else {
                &self.active_viewpoint
            },
        ) {
            self.activate_viewpoint(&id);
            if self
                .project
                .workspace
                .viewpoints
                .iter()
                .any(|v| v.id == id && v.kind == ViewpointKind::ThreeD && v.source.is_none())
            {
                self.frame_model();
            }
        }
        ui.collapsing("Adicionar vista", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.viewpoint_name)
                    .hint_text("Nome da nova vista"),
            );
            ui.horizontal_wrapped(|ui| {
                for (kind, label) in [
                    (ViewpointKind::ThreeD, "3D"),
                    (ViewpointKind::Section, "Corte"),
                    (ViewpointKind::Elevation, "Elevação"),
                    (ViewpointKind::Detail, "Detalhe"),
                    (ViewpointKind::FloorPlan, "Planta"),
                ] {
                    if ui.button(label).clicked() {
                        self.add_viewpoint(kind);
                    }
                }
            });
        });
        if let Some(v) = self.project.workspace.viewpoints.iter_mut().find(|v| {
            v.id == self.active_viewpoint
                && matches!(v.kind, ViewpointKind::Section | ViewpointKind::Elevation)
        }) {
            ui.collapsing("Posição e direção", |ui| {
                ui.add(
                    egui::DragValue::new(&mut v.marker[0])
                        .prefix("X ")
                        .suffix(" m")
                        .speed(0.1),
                );
                ui.add(
                    egui::DragValue::new(&mut v.marker[1])
                        .prefix("Y ")
                        .suffix(" m")
                        .speed(0.1),
                );
                ui.add(
                    egui::DragValue::new(&mut v.camera.yaw_deg)
                        .prefix("Direção ")
                        .suffix("°")
                        .speed(1.),
                );
            });
        }
    }

    fn saved_views_map(&mut self, ui: &mut egui::Ui) {
        ui.strong("Vistas salvas");
        let views = self
            .project
            .workspace
            .saved_views
            .iter()
            .map(|v| (v.id.clone(), v.title.clone()))
            .collect();
        if self.project.workspace.saved_views.is_empty() {
            ui.weak("Salve a vista aberta para usá-la em uma prancha.");
        }
        if let Some(id) = organizer::tree(
            ui,
            views,
            &self.project.workspace.folders,
            &self.selected_view,
        ) {
            self.activate_saved_view(&id);
        }
        ui.collapsing("Salvar vista atual", |ui| {
            ui.label("Nome da vista");
            ui.text_edit_singleline(&mut self.saved_view_name);
            if ui.button("Salvar vista").clicked() {
                self.capture_saved_view();
            }
        });
        if let Some(view) = self
            .project
            .workspace
            .saved_views
            .iter_mut()
            .find(|v| v.id == self.selected_view)
        {
            ui.separator();
            ui.collapsing("Editar vista selecionada", |ui| {
                ui.label("Nome");
                ui.text_edit_singleline(&mut view.title);
                ui.label("Escala física da vista (ex.: 1:50 ou 1:100)");
                ui.text_edit_singleline(&mut view.scale);
                if let Err(err) = PrintScale::parse(&view.scale) {
                    ui.colored_label(
                        Color32::from_rgb(231, 144, 104),
                        format!("Escala inválida: {err}"),
                    );
                }
                ui.separator();
                ui.strong("Representação técnica");
                egui::ComboBox::from_id_salt("graphic_preset")
                    .selected_text(view.graphics.preset.label())
                    .show_ui(ui, |ui| {
                        for preset in [
                            GraphicPreset::Technical,
                            GraphicPreset::Monochrome,
                            GraphicPreset::Conceptual,
                        ] {
                            ui.selectable_value(&mut view.graphics.preset, preset, preset.label());
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("Espessura da pena (mm)");
                    ui.add(
                        egui::DragValue::new(&mut view.graphics.line_width_mm)
                            .range(0.05..=2.0)
                            .speed(0.01),
                    );
                });
                egui::ComboBox::from_id_salt("hatch_preset")
                    .selected_text(view.graphics.hatch.label())
                    .show_ui(ui, |ui| {
                        for hatch in [
                            HatchPattern::None,
                            HatchPattern::Diagonal,
                            HatchPattern::Cross,
                        ] {
                            ui.selectable_value(&mut view.graphics.hatch, hatch, hatch.label());
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("Espaçamento de hachura (mm)");
                    ui.add(
                        egui::DragValue::new(&mut view.graphics.hatch_spacing_mm)
                            .range(0.3..=20.0)
                            .speed(0.1),
                    );
                });
                ui.checkbox(
                    &mut view.graphics.auto_dimensions,
                    "Cotas automáticas (medidas reais)",
                );
                ui.checkbox(
                    &mut view.graphics.hide_occluded_edges,
                    "Ocultar arestas atrás dos elementos (experimental)",
                );
                ui.small(
                    "A ocultação é amostrada e vale para 3D/elevações de geometria prismática.",
                );
                ui.label("Combinação de camadas");
                ui.text_edit_singleline(&mut view.layer_preset);
                ui.label("Observações");
                ui.text_edit_multiline(&mut view.notes);
            });
        }
        ui.separator();
        egui::CollapsingHeader::new("Tabelas")
            .default_open(false)
            .show(ui, |ui| {
                let schedules: Vec<_> = self
                    .project
                    .workspace
                    .schedules
                    .iter()
                    .map(|s| (s.id.clone(), s.title.clone(), s.kind))
                    .collect();
                for (id, title, kind) in schedules {
                    if ui
                        .selectable_label(
                            self.selected_schedule == id,
                            format!("{} · {}", title, kind.label()),
                        )
                        .clicked()
                    {
                        self.selected_schedule = id;
                    }
                }
                ui.separator();
                ui.collapsing("Nova tabela", |ui| {
                    ui.label("Nome da tabela");
                    ui.text_edit_singleline(&mut self.schedule_name);
                    egui::ComboBox::from_id_salt("schedule_kind")
                        .selected_text(self.schedule_kind.label())
                        .show_ui(ui, |ui| {
                            for kind in [
                                ScheduleKind::Levels,
                                ScheduleKind::Elements,
                                ScheduleKind::Walls,
                                ScheduleKind::Views,
                            ] {
                                ui.selectable_value(&mut self.schedule_kind, kind, kind.label());
                            }
                        });
                    if ui.button("+ Criar tabela").clicked() {
                        self.add_schedule();
                    }
                });
            });
        if let Some(table) = self
            .project
            .workspace
            .schedules
            .iter()
            .find(|s| s.id == self.selected_schedule)
        {
            ui.separator();
            self.table_preview(ui, table);
        }
    }

    fn sheet_map(&mut self, ui: &mut egui::Ui) {
        ui.strong("Pranchas do projeto");
        let w = &self.project.workspace;
        if w.sheets.is_empty() {
            ui.weak("Crie uma prancha para reunir vistas em uma folha.");
        }
        let sheets = w
            .sheets
            .iter()
            .map(|s| (s.id.clone(), format!("{} · {}", s.number, s.title)))
            .collect();
        if let Some(id) = organizer::tree(ui, sheets, &w.folders, &self.selected_sheet) {
            self.selected_sheet = id;
            self.preview_sheet = true;
        }
        egui::CollapsingHeader::new("Nova prancha")
            .default_open(self.project.workspace.sheets.is_empty())
            .show(ui, |ui| {
                ui.label("Número");
                ui.text_edit_singleline(&mut self.sheet_number);
                ui.label("Título");
                ui.text_edit_singleline(&mut self.sheet_name);
                let paper = self
                    .project
                    .workspace
                    .masters
                    .iter()
                    .find(|m| Some(&m.id) == self.project.workspace.default_master.as_ref())
                    .map_or("A3 paisagem", |m| m.name.as_str());
                ui.weak(format!("Papel · {paper}"));
                if ui.button("Criar prancha").clicked() {
                    self.add_sheet();
                }
            });
        if let Some(s) = self
            .project
            .workspace
            .sheets
            .iter()
            .find(|s| s.id == self.selected_sheet)
        {
            ui.separator();
            ui.strong(format!("Desenhos em {}", s.number));
            let mut remove = None;
            for p in &s.placements {
                if let Some(v) = self
                    .project
                    .workspace
                    .saved_views
                    .iter()
                    .find(|v| v.id == p.saved_view_id)
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&v.title);
                        if ui
                            .small_button("×")
                            .on_hover_text("Retirar esta vista da prancha")
                            .clicked()
                        {
                            remove = Some(p.id.clone());
                        }
                    });
                }
            }
            let has_room = s.placements.len() < 4;
            if let Some(id) = remove
                && let Some(sheet) = self
                    .project
                    .workspace
                    .sheets
                    .iter_mut()
                    .find(|s| s.id == self.selected_sheet)
            {
                sheet.placements.retain(|p| p.id != id);
                self.status = "Vista retirada da prancha.".into();
            }
            let w = &self.project.workspace;
            if w.saved_views.is_empty() {
                if ui.button("Salvar uma vista para inserir").clicked() {
                    self.tab = NavigatorTab::SavedViews;
                    self.preview_sheet = false;
                }
            } else if has_room {
                ui.menu_button("Inserir vista…", |ui| {
                    let mut pick = None;
                    for v in &self.project.workspace.saved_views {
                        if ui.button(&v.title).clicked() {
                            pick = Some(v.id.clone());
                            ui.close();
                        }
                    }
                    if let Some(id) = pick {
                        self.selected_view = id;
                        self.add_view_to_sheet();
                    }
                });
            } else {
                ui.weak("Os quatro quadros estão preenchidos.");
            }
            if ui.button("Exportar PDF").clicked() {
                self.export_selected_sheet();
            }
        }
        ui.separator();
        self.master_map(ui);
    }

    fn publisher_map(&mut self, ui: &mut egui::Ui) {
        ui.strong("Conjuntos para publicar");
        let w = &self.project.workspace;
        if w.publisher_sets.is_empty() {
            ui.weak("Reúna pranchas, vistas ou tabelas para exportá-las juntas.");
        }
        for s in &w.publisher_sets {
            ui.selectable_value(&mut self.active_publisher, s.id.clone(), &s.title);
        }
        egui::CollapsingHeader::new("Novo conjunto")
            .default_open(w.publisher_sets.is_empty())
            .show(ui, |ui| {
                ui.label("Nome do conjunto");
                ui.text_edit_singleline(&mut self.publisher_name);
                if ui.button("Criar conjunto").clicked() {
                    self.add_publisher();
                }
            });
        let w = &self.project.workspace;
        let Some(s) = w
            .publisher_sets
            .iter()
            .find(|s| s.id == self.active_publisher)
        else {
            return;
        };
        ui.separator();
        ui.strong(&s.title);
        let choices: Vec<_> = w
            .sheets
            .iter()
            .map(|v| {
                (
                    PublishSource::Sheet,
                    v.id.clone(),
                    format!("{} · {}", v.number, v.title),
                    "PDF",
                )
            })
            .chain(w.saved_views.iter().map(|v| {
                (
                    PublishSource::SavedView,
                    v.id.clone(),
                    v.title.clone(),
                    "JSON",
                )
            }))
            .chain(w.schedules.iter().map(|v| {
                (
                    PublishSource::Schedule,
                    v.id.clone(),
                    v.title.clone(),
                    "CSV",
                )
            }))
            .collect();
        let empty = s.items.is_empty();
        let mut remove = None;
        for item in &s.items {
            if let Some((_, _, title, ext)) = choices
                .iter()
                .find(|(kind, id, _, _)| *kind == item.source && id == &item.source_id)
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{title} · {ext}"));
                    if ui
                        .small_button("×")
                        .on_hover_text("Retirar do conjunto")
                        .clicked()
                    {
                        remove = Some(item.id.clone());
                    }
                });
            }
        }
        if let Some(id) = remove
            && let Some(set) = self
                .project
                .workspace
                .publisher_sets
                .iter_mut()
                .find(|s| s.id == self.active_publisher)
        {
            set.items.retain(|p| p.id != id);
            self.status = "Item retirado do conjunto.".into();
        }
        if choices.is_empty() {
            ui.weak("Crie uma prancha, vista salva ou tabela para adicionar ao conjunto.");
        } else {
            ui.menu_button("Adicionar ao conjunto…", |ui| {
                for (kind, id, title, ext) in choices {
                    if ui.button(format!("{title} · {ext}")).clicked() {
                        match kind {
                            PublishSource::Sheet => self.selected_sheet = id,
                            PublishSource::SavedView => self.selected_view = id,
                            PublishSource::Schedule => self.selected_schedule = id,
                        }
                        self.append_publisher_item(kind);
                        ui.close();
                    }
                }
            });
        }
        ui.label("Pasta de destino");
        ui.text_edit_singleline(&mut self.publisher_dir);
        if ui
            .add_enabled(!empty, egui::Button::new("Exportar conjunto"))
            .clicked()
        {
            self.publish_active_set();
        }
    }
}

impl StudioApp {
    fn table_preview(&self, ui: &mut egui::Ui, table: &Schedule) {
        ui.strong(&table.title);
        let project = &self.project;
        let mut rows = Vec::new();
        let labels = match table.kind {
            ScheduleKind::Levels => {
                for l in project.levels.iter().take(8) {
                    rows.push((l.name.clone(), format!("{:.2} m", l.elevation_m)));
                }
                ("Pavimento", "Cota")
            }
            ScheduleKind::Elements => {
                for e in project.elements.iter().take(8) {
                    let name = match e {
                        civil_core::Element::Sketch(s) => match s.kind {
                            civil_core::sketch::Kind::Line => "Linha",
                            civil_core::sketch::Kind::Arc => "Arco",
                            civil_core::sketch::Kind::Face => "Face",
                        },
                        civil_core::Element::Part(p) => p.tool.name(),
                        civil_core::Element::Wall(_) => "Parede",
                        civil_core::Element::Slab(_) => "Laje",
                        civil_core::Element::Extrusion(_) => "Volume",
                    };
                    let level = project
                        .levels
                        .iter()
                        .find(|l| l.id == e.level_id())
                        .map_or(e.level_id(), |l| l.name.as_str());
                    rows.push((name.into(), level.into()));
                }
                ("Elemento", "Pavimento")
            }
            ScheduleKind::Walls => {
                for w in project
                    .elements
                    .iter()
                    .filter_map(|e| {
                        if let civil_core::Element::Wall(w) = e {
                            Some(w)
                        } else {
                            None
                        }
                    })
                    .take(8)
                {
                    rows.push((w.classification.clone(), format!("{:.2} m", w.length_m())));
                }
                ("Parede", "Comprimento")
            }
            ScheduleKind::Views => {
                for v in project.workspace.saved_views.iter().take(8) {
                    rows.push((v.title.clone(), v.scale.clone()));
                }
                ("Vista salva", "Escala")
            }
        };
        if rows.is_empty() {
            ui.weak("Nenhum item para esta tabela.");
            return;
        }
        egui::Grid::new(("table-preview", &table.id))
            .striped(true)
            .num_columns(2)
            .show(ui, |ui| {
                ui.strong(labels.0);
                ui.strong(labels.1);
                ui.end_row();
                for (a, b) in rows {
                    ui.label(a);
                    ui.label(b);
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cad::tests::button;

    #[test]
    fn navigate_stories_place_a_view_and_link_the_sheet_for_publishing() {
        let ctx = egui::Context::default();
        studio::theme(&ctx);
        ctx.global_style_mut(|s| s.animation_time = 0.);
        let mut app = StudioApp::default();
        app.new_project();
        let ground = app.active_viewpoint.clone();
        app.story_name = "Mezanino".into();
        button(&ctx, &mut app, "Adicionar pavimento");
        button(&ctx, &mut app, "Criar e abrir planta");
        assert_eq!(app.project.levels.len(), 2);
        let upper = app.active_viewpoint.clone();
        assert_ne!(ground, upper);
        assert_eq!(app.active_level, app.project.levels[1].id);
        button(&ctx, &mut app, "Modelo 3D");
        assert_ne!(app.active_viewpoint, upper);
        button(&ctx, &mut app, "Planta");
        assert_eq!(app.active_viewpoint, upper);
        button(&ctx, &mut app, "Térreo   ·   0.00 m");
        assert_eq!(app.active_viewpoint, ground);

        button(&ctx, &mut app, "Vistas");
        app.saved_view_name = "Planta do teste".into();
        button(&ctx, &mut app, "Salvar vista atual");
        button(&ctx, &mut app, "Salvar vista");
        assert_eq!(app.project.workspace.saved_views[0].viewpoint_id, ground);
        let view = app.selected_view.clone();

        button(&ctx, &mut app, "Pranchas");
        app.sheet_number = "A-05".into();
        app.sheet_name = "Térreo".into();
        button(&ctx, &mut app, "Criar prancha");
        assert!(app.preview_sheet);
        button(&ctx, &mut app, "Inserir vista…");
        button(&ctx, &mut app, "Planta do teste");
        assert_eq!(
            app.project.workspace.sheets[0].placements[0].saved_view_id,
            view
        );

        button(&ctx, &mut app, "Publicar");
        button(&ctx, &mut app, "Criar conjunto");
        button(&ctx, &mut app, "Adicionar ao conjunto…");
        button(&ctx, &mut app, "A-05 · Térreo · PDF");
        let published = &app.project.workspace.publisher_sets[0].items[0];
        assert_eq!(published.source, PublishSource::Sheet);
        assert_eq!(published.source_id, app.project.workspace.sheets[0].id);
        button(&ctx, &mut app, "Projeto");
        button(&ctx, &mut app, "Mezanino   ·   3.00 m");
        assert!(!app.preview_sheet);
        assert_eq!(app.active_viewpoint, upper);
        app.project.validate().unwrap();
    }
    #[test]
    fn inserting_after_removal_fills_the_gap() {
        let mut app = StudioApp::default();
        app.capture_saved_view();
        app.add_sheet();
        for _ in 0..4 {
            app.add_view_to_sheet();
        }
        let sheet = &mut app.project.workspace.sheets[0];
        let first = sheet.placements.remove(0);
        app.add_view_to_sheet();
        let last = app.project.workspace.sheets[0].placements.last().unwrap();
        assert_eq!((first.x_mm, first.y_mm), (last.x_mm, last.y_mm));
    }
}
