mod author;
mod cad;
mod files;
mod studio;
mod toolbar;
mod toolbox;
use files::DocumentAction;
mod masters;
mod navigator;
mod organizer;
mod plan;
mod pull;
mod wall_editor;
use civil_core::documentation::{self, Sheet, SheetPlacement};
use civil_core::navigation::{
    Camera, ProjectionMode, PublishFormat, PublishItem, PublishSource, PublisherSet, Schedule,
    ScheduleKind, ScreenBounds, SelectionMode, ViewpointKind, Workspace, select_projected,
    selection_mode,
};
use civil_core::technical::{self, GraphicPreset, HatchPattern, PrintScale};
use civil_core::{Level, Project};
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Sense, Stroke, Vec2};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavigatorTab {
    ProjectMap,
    SavedViews,
    Layouts,
    Publisher,
}

struct StudioApp {
    toolbox: toolbox::Toolbox,
    cad: cad::Cad,
    author: Option<author::Author>,
    preserve_wall_body: bool,
    wall_editor: Option<civil_core::Wall>,
    building: String,
    building_name: String,
    building_origin: f64,
    nav_query: String,
    navigator_visible: bool,
    master_selection: String,
    master_edit: Option<civil_core::masters::MasterLayout>,
    nav_preview: organizer::Preview,
    organizer: bool,
    org_point: String,
    folder_path: String,
    rectangle: Option<plan::RectangleTool>,
    plan_view: Option<(String, plan::PlanView)>,
    saved_snapshot: Project,
    pending_document: Option<DocumentAction>,
    allow_close: bool,
    welcome_dismissed: bool,
    project: Project,
    file_path: String,
    status: String,
    tab: NavigatorTab,
    active_level: String,
    active_viewpoint: String,
    selected_view: String,
    selected_schedule: String,
    selected_sheet: String,
    sheet_name: String,
    sheet_number: String,
    preview_sheet: bool,
    active_publisher: String,
    show_markers: bool,
    selected_markers: Vec<String>,
    drag_start: Option<Pos2>,
    drag_end: Option<Pos2>,
    orbit_tool: bool,
    project_info_open: bool,
    help_open: bool,
    story_name: String,
    story_elevation: f64,
    viewpoint_name: String,
    saved_view_name: String,
    schedule_name: String,
    schedule_kind: ScheduleKind,
    publisher_name: String,
    publisher_dir: String,
    custom_key: String,
    custom_value: String,
}

impl Default for StudioApp {
    fn default() -> Self {
        let project = Project::default();
        let active_viewpoint = project
            .workspace
            .viewpoints
            .first()
            .map(|v| v.id.clone())
            .unwrap_or_default();
        Self {
            toolbox: Default::default(),
            saved_snapshot: project.clone(),
            pending_document: None,
            allow_close: false,
            welcome_dismissed: false,
            plan_view: None,
            project,
            cad: Default::default(),
            author: None,
            preserve_wall_body: false,
            wall_editor: None,
            building: String::new(),
            building_name: String::new(),
            building_origin: 0.,
            nav_query: String::new(),
            navigator_visible: true,
            master_selection: String::new(),
            master_edit: None,
            nav_preview: Default::default(),
            organizer: false,
            org_point: String::new(),
            folder_path: String::new(),
            rectangle: None,
            file_path: String::new(),
            status: "Escolha uma ferramenta para começar.".into(),
            tab: NavigatorTab::ProjectMap,
            active_level: "P0".into(),
            active_viewpoint,
            selected_view: String::new(),
            selected_schedule: String::new(),
            selected_sheet: String::new(),
            sheet_name: "Prancha de arquitetura".into(),
            sheet_number: "A-01".into(),
            preview_sheet: false,
            active_publisher: String::new(),
            show_markers: false,
            selected_markers: Vec::new(),
            drag_start: None,
            drag_end: None,
            orbit_tool: false,
            project_info_open: false,
            help_open: false,
            story_name: "Novo pavimento".into(),
            story_elevation: 3.0,
            viewpoint_name: String::new(),
            saved_view_name: "Vista 3D".into(),
            schedule_name: "Tabela de pavimentos".into(),
            schedule_kind: ScheduleKind::Levels,
            publisher_name: "Emissão 01".into(),
            publisher_dir: "publicacoes".into(),
            custom_key: String::new(),
            custom_value: String::new(),
        }
    }
}

impl StudioApp {
    fn replace_project(&mut self, mut project: Project) {
        project.refresh_markers();
        if project.workspace.viewpoints.is_empty() {
            // Projects saved with the original schema had no navigator section.
            project.workspace = Workspace::new_project(&project.levels);
        }
        let active = project
            .workspace
            .viewpoints
            .iter()
            .find(|v| Some(&v.id) == project.workspace.active_viewpoint.as_ref())
            .or_else(|| project.workspace.viewpoints.first());
        self.active_level = active
            .and_then(|v| v.level_id.clone())
            .or_else(|| project.levels.first().map(|l| l.id.clone()))
            .unwrap_or_default();
        self.active_viewpoint = active.map(|v| v.id.clone()).unwrap_or_default();
        self.saved_view_name = active.map(|v| v.title.clone()).unwrap_or_default();
        self.toolbox = Default::default();
        self.project_info_open = false;
        self.custom_key.clear();
        self.custom_value.clear();
        self.tab = NavigatorTab::ProjectMap;
        self.active_publisher.clear();
        self.selected_markers.clear();
        self.selected_view.clear();
        self.selected_schedule.clear();
        self.selected_sheet.clear();
        self.preview_sheet = false;
        self.author = None;
        self.wall_editor = None;
        self.building.clear();
        self.nav_query.clear();
        self.nav_preview = Default::default();
        self.organizer = false;
        self.master_selection.clear();
        self.master_edit = None;
        self.org_point.clear();
        self.folder_path.clear();
        self.cad = Default::default();
        self.rectangle = None;
        self.plan_view = None;
        self.welcome_dismissed = false;
        self.orbit_tool = false;
        self.drag_start = None;
        self.drag_end = None;
        self.saved_snapshot = project.clone();
        self.project = project;
    }

    fn new_project(&mut self) {
        self.replace_project(Project::default());
        self.file_path.clear();
        self.switch_canvas(ViewpointKind::FloorPlan);
        self.status = "Escolha uma ferramenta para começar.".into();
    }

    fn add_story(&mut self) {
        let name = self.story_name.trim();
        if name.is_empty() || !self.story_elevation.is_finite() {
            self.status = "Informe nome e cota válidos para o pavimento".into();
            return;
        }
        let mut num = self.project.levels.len();
        let id = loop {
            let candidate = format!("P{num}");
            if self.project.levels.iter().all(|l| l.id != candidate) {
                break candidate;
            }
            num += 1;
        };
        let base = self
            .project
            .buildings
            .get(&self.building)
            .copied()
            .unwrap_or(0.);
        if !self.building.is_empty() {
            self.project
                .level_buildings
                .insert(id.clone(), self.building.clone());
        }
        self.project.levels.push(Level {
            id: id.clone(),
            name: name.to_owned(),
            elevation_m: self.story_elevation + base,
        });
        self.project.workspace.new_viewpoint(
            format!("Planta — {name}"),
            ViewpointKind::FloorPlan,
            Some(id.clone()),
        );
        self.active_level = id;
        self.story_name = "Novo pavimento".into();
        self.story_elevation += 3.0;
        self.status = "Pavimento e ponto de vista da planta criados".into();
    }

    fn add_viewpoint(&mut self, kind: ViewpointKind) {
        let title = if self.viewpoint_name.trim().is_empty() {
            format!(
                "{} {}",
                kind.label(),
                self.project.workspace.viewpoints.len() + 1
            )
        } else {
            self.viewpoint_name.trim().to_owned()
        };
        let level_id = if kind == ViewpointKind::ThreeD {
            None
        } else {
            Some(self.active_level.clone())
        };
        let id = self
            .project
            .workspace
            .new_viewpoint(title.clone(), kind, level_id);
        let n = self.project.workspace.viewpoints.len();
        if let Some(item) = self.project.workspace.viewpoints.last_mut() {
            let z = self
                .project
                .levels
                .iter()
                .find(|l| item.level_id.as_ref() == Some(&l.id))
                .map_or(0.0, |l| l.elevation_m);
            item.marker = [
                -6.0 + ((n - 1) % 7) as f64 * 2.0,
                -4.0 + ((n - 1) / 7) as f64 * 2.0,
                z,
            ];
        }
        self.activate_viewpoint(&id);
        self.viewpoint_name.clear();
        self.status = format!("Ponto de vista criado: {title}");
    }

    fn activate_viewpoint(&mut self, id: &str) {
        if let Some(item) = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == id)
        {
            self.cad.pull = None;
            self.author = None;
            self.active_viewpoint = id.to_owned();
            self.project.workspace.active_viewpoint = Some(id.to_owned());
            self.saved_view_name = item.title.clone();
            self.drag_start = None;
            self.drag_end = None;
            self.rectangle = None;
            self.orbit_tool = false;
            self.cad.open = false;
            self.preview_sheet = false;
            self.project.workspace.camera = item.camera.clone();
            if let Some(level) = &item.level_id {
                self.active_level = level.clone();
            }
            self.status = match item.kind {
                ViewpointKind::ThreeD => {
                    "Arraste com o botão direito para girar o modelo e use a roda para ampliar."
                        .into()
                }
                _ => format!("Vista aberta · {}", item.title),
            };
        }
    }

    fn capture_saved_view(&mut self) {
        let title = self.saved_view_name.trim();
        if title.is_empty() {
            self.status = "Informe um nome para a vista salva".into();
            return;
        }
        let id = self.active_viewpoint.clone();
        let camera = self.project.workspace.camera.clone();
        match self
            .project
            .workspace
            .save_view(&id, title.to_owned(), camera)
        {
            Ok(new_id) => {
                self.selected_view = new_id;
                self.tab = NavigatorTab::SavedViews;
                self.status = format!("Vista salva: {title}");
            }
            Err(err) => self.status = err,
        }
    }

    fn activate_saved_view(&mut self, id: &str) {
        if let Some(view) = self
            .project
            .workspace
            .saved_views
            .iter()
            .find(|v| v.id == id)
        {
            self.author = None;
            self.cad.pull = None;
            if let Some(level) = self
                .project
                .workspace
                .viewpoints
                .iter()
                .find(|v| v.id == view.viewpoint_id)
                .and_then(|v| v.level_id.clone())
            {
                self.active_level = level;
            }
            self.project.workspace.camera = view.camera.clone();
            self.active_viewpoint = view.viewpoint_id.clone();
            self.project.workspace.active_viewpoint = Some(view.viewpoint_id.clone());
            self.saved_view_name = view.title.clone();
            self.rectangle = None;
            self.cad.open = false;
            self.orbit_tool = false;
            self.selected_view = id.into();
            self.preview_sheet = false;
            self.status = format!("Vista aberta · {}", view.title);
        }
    }

    fn add_schedule(&mut self) {
        let title = self.schedule_name.trim().to_owned();
        if title.is_empty() {
            self.status = "Informe um nome para a tabela".into();
            return;
        }
        let id = self.project.workspace.allocate_id("table");
        self.project.workspace.schedules.push(Schedule {
            id: id.clone(),
            title: title.clone(),
            kind: self.schedule_kind,
        });
        self.selected_schedule = id;
        self.status = format!("Tabela criada: {title}");
    }

    fn add_sheet(&mut self) {
        let title = self.sheet_name.trim();
        let number = self.sheet_number.trim();
        if title.is_empty() || number.is_empty() {
            self.status = "Informe nome e número da prancha".into();
            return;
        }
        let id = self.project.workspace.allocate_id("sheet");
        let mut sheet = Sheet::a3_landscape(id.clone(), number.to_owned(), title.to_owned());
        if let Some(m) = self
            .project
            .workspace
            .masters
            .iter()
            .find(|m| self.project.workspace.default_master.as_ref() == Some(&m.id))
            && let Err(e) = m.fit_sheet(&mut sheet)
        {
            self.status = e;
            return;
        }
        self.project.workspace.sheets.push(sheet);
        self.sheet_number = (1..)
            .map(|i| format!("A-{i:02}"))
            .find(|candidate| {
                self.project
                    .workspace
                    .sheets
                    .iter()
                    .all(|s| &s.number != candidate)
            })
            .unwrap();
        self.selected_sheet = id;
        self.preview_sheet = true;
        self.status = "Prancha criada. Adicione uma vista salva para preencher.".into();
    }

    fn add_view_to_sheet(&mut self) {
        let view_id = self.selected_view.clone();
        let Some(_saved) = self
            .project
            .workspace
            .saved_views
            .iter()
            .find(|v| v.id == view_id)
        else {
            self.status = "Selecione primeiro uma vista salva".into();
            return;
        };
        let id = self.project.workspace.allocate_id("placement");
        let Some(sheet) = self
            .project
            .workspace
            .sheets
            .iter_mut()
            .find(|s| s.id == self.selected_sheet)
        else {
            self.status = "Crie ou selecione uma prancha".into();
            return;
        };
        let sx = sheet.width_mm / 420.;
        let sy = sheet.height_mm / 297.;
        let width_mm = 178.0 * sx;
        let height_mm = 102.0 * sy;
        let available = (0..4)
            .map(|slot| {
                (
                    (18.0 + (slot % 2) as f64 * 190.0) * sx,
                    (22.0 + (slot / 2) as f64 * 110.0) * sy,
                )
            })
            .find(|&(x, y)| {
                sheet.placements.iter().all(|other| {
                    other.x_mm + other.width_mm <= x
                        || x + width_mm <= other.x_mm
                        || other.y_mm + other.height_mm <= y
                        || y + height_mm <= other.y_mm
                })
            });
        let Some((x_mm, y_mm)) = available else {
            self.status = "Os quatro quadros automáticos desta prancha estão ocupados".into();
            return;
        };
        let frame = SheetPlacement {
            id,
            saved_view_id: view_id,
            x_mm,
            y_mm,
            width_mm,
            height_mm,
        };
        sheet.placements.push(frame);
        if let Err(err) = sheet.validate() {
            sheet.placements.pop();
            self.status = format!("Prancha inválida: {err}");
            return;
        }
        self.preview_sheet = true;
        self.status = "Vista inserida. Confira o desenho na prancha.".into();
    }

    fn export_selected_sheet(&mut self) {
        let Some(sheet) = self
            .project
            .workspace
            .sheets
            .iter()
            .find(|s| s.id == self.selected_sheet)
        else {
            self.status = "Selecione uma prancha".into();
            return;
        };
        match documentation::export_sheet_pdf(&self.project, sheet) {
            Ok(bytes) => {
                let safe_name: String = sheet
                    .number
                    .chars()
                    .map(|ch| {
                        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                            ch
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let path = match files::choose_path(
                    files::Dialog::SavePdf,
                    &format!("Prancha_{safe_name}.pdf"),
                ) {
                    Ok(Some(path)) => path,
                    Ok(None) => return,
                    Err(err) => {
                        self.status = err;
                        return;
                    }
                };
                match fs::write(&path, bytes) {
                    Ok(()) => self.status = format!("PDF vetorial exportado: {}", path.display()),
                    Err(err) => self.status = format!("Erro ao exportar PDF: {err}"),
                }
            }
            Err(err) => self.status = format!("Falha ao publicar prancha: {err}"),
        }
    }

    fn add_publisher(&mut self) {
        let title = self.publisher_name.trim().to_owned();
        if title.is_empty() {
            self.status = "Informe o nome do conjunto".into();
            return;
        }
        let id = self.project.workspace.allocate_id("publish");
        self.project.workspace.publisher_sets.push(PublisherSet {
            id: id.clone(),
            title: title.clone(),
            items: Vec::new(),
        });
        self.active_publisher = id;
        self.status = format!("Conjunto criado: {title}");
    }

    fn append_publisher_item(&mut self, source: PublishSource) {
        let source_id = match source {
            PublishSource::SavedView => self.selected_view.clone(),
            PublishSource::Schedule => self.selected_schedule.clone(),
            PublishSource::Sheet => self.selected_sheet.clone(),
        };
        let exists = match source {
            PublishSource::SavedView => self
                .project
                .workspace
                .saved_views
                .iter()
                .any(|v| v.id == source_id),
            PublishSource::Schedule => self
                .project
                .workspace
                .schedules
                .iter()
                .any(|v| v.id == source_id),
            PublishSource::Sheet => self
                .project
                .workspace
                .sheets
                .iter()
                .any(|v| v.id == source_id),
        };
        if !exists {
            self.status = "Escolha uma vista, tabela ou prancha para publicar.".into();
            return;
        }
        let id = self.project.workspace.allocate_id("item");
        let set = self
            .project
            .workspace
            .publisher_sets
            .iter_mut()
            .find(|set| set.id == self.active_publisher);
        if let Some(set) = set {
            set.items.push(PublishItem {
                id,
                source,
                source_id,
                format: match source {
                    PublishSource::SavedView => PublishFormat::Json,
                    PublishSource::Schedule => PublishFormat::Csv,
                    PublishSource::Sheet => PublishFormat::Pdf,
                },
            });
            self.status = "Item adicionado ao conjunto.".into();
        } else {
            self.status = "Crie ou selecione um conjunto publicador".into();
        }
    }

    fn publish_active_set(&mut self) {
        if let Err(err) = self.project.validate() {
            self.status = format!("Publicação bloqueada: {err}");
            return;
        }
        let Some(set) = self
            .project
            .workspace
            .publisher_sets
            .iter()
            .find(|s| s.id == self.active_publisher)
            .cloned()
        else {
            self.status = "Selecione um conjunto publicador".into();
            return;
        };
        let dest = PathBuf::from(self.publisher_dir.trim());
        if self.publisher_dir.trim().is_empty() {
            self.status = "Informe a pasta de publicação".into();
            return;
        }
        if let Err(err) = fs::create_dir_all(&dest) {
            self.status = format!("Erro ao criar pasta: {err}");
            return;
        }
        let mut count = 0;
        for item in &set.items {
            let output: Result<(String, Vec<u8>), String> = match item.source {
                PublishSource::SavedView => self
                    .project
                    .workspace
                    .saved_views
                    .iter()
                    .find(|v| v.id == item.source_id)
                    .ok_or("Vista inexistente".to_owned())
                    .and_then(|v| {
                        serde_json::to_string_pretty(v)
                            .map(|data| (String::from("json"), data.into_bytes()))
                            .map_err(|err| err.to_string())
                    }),
                PublishSource::Schedule => self
                    .project
                    .workspace
                    .schedules
                    .iter()
                    .find(|v| v.id == item.source_id)
                    .ok_or("Tabela inexistente".to_owned())
                    .map(|s| {
                        (
                            String::from("csv"),
                            schedule_csv(&self.project, s.kind).into_bytes(),
                        )
                    }),
                PublishSource::Sheet => self
                    .project
                    .workspace
                    .sheets
                    .iter()
                    .find(|s| s.id == item.source_id)
                    .ok_or("Prancha não encontrada".to_owned())
                    .and_then(|s| {
                        documentation::export_sheet_pdf(&self.project, s)
                            .map(|pdf| ("pdf".to_owned(), pdf))
                    }),
            };
            match output {
                Ok((ext, data)) => {
                    let safe_id: String = item
                        .id
                        .chars()
                        .map(|ch| {
                            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                                ch
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    let filepath = dest.join(format!("{safe_id}.{ext}"));
                    if let Err(err) = fs::write(&filepath, data) {
                        self.status = format!("Publicação interrompida: {err}");
                        return;
                    }
                    count += 1;
                }
                Err(err) => {
                    self.status = err;
                    return;
                }
            }
        }
        let folder = std::path::absolute(&dest).unwrap_or(dest);
        self.status = format!("{count} arquivo(s) exportado(s) para {}", folder.display());
    }

    fn project_info_window(&mut self, ctx: &egui::Context) {
        if !self.project_info_open {
            return;
        }
        egui::Window::new("Informações do projeto")
            .vscroll(true)
            .open(&mut self.project_info_open)
            .default_width(480.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.label("Nome do projeto");
                ui.text_edit_singleline(&mut self.project.name);
                let info = &mut self.project.information;
                ui.label("Código do projeto");
                ui.text_edit_singleline(&mut info.project_code);
                ui.label("Endereço / Local");
                ui.text_edit_singleline(&mut info.address);
                ui.label("Cliente");
                ui.text_edit_singleline(&mut info.client);
                ui.label("Arquiteto / Responsável");
                ui.text_edit_singleline(&mut info.architect);
                ui.label("Empresa / Engenharia");
                ui.text_edit_singleline(&mut info.engineering_company);
                ui.label("Fase");
                ui.text_edit_singleline(&mut info.phase);
                ui.label("Revisão");
                ui.text_edit_singleline(&mut info.revision);
                ui.label("Descrição");
                ui.text_edit_multiline(&mut info.description);
                ui.separator();
                ui.collapsing("Campos personalizados", |ui| {
                    let entries: Vec<_> = info
                        .custom
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (key, value) in entries {
                        ui.horizontal(|ui| {
                            ui.label(format!("{key}: {value}"));
                            if ui.small_button("Excluir").clicked() {
                                info.custom.remove(&key);
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_key)
                                .hint_text("Nome do campo")
                                .desired_width(125.),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_value)
                                .hint_text("Valor")
                                .desired_width(165.),
                        );
                        if ui.button("Adicionar").clicked() && !self.custom_key.trim().is_empty() {
                            info.custom.insert(
                                self.custom_key.trim().to_owned(),
                                self.custom_value.clone(),
                            );
                            self.custom_key.clear();
                            self.custom_value.clear();
                        }
                    });
                });
                ui.small("Salve o projeto para guardar estas informações.");
            });
    }

    fn draw_sheet_preview(&mut self, ui: &mut egui::Ui) {
        let Some(sheet) = self
            .project
            .workspace
            .sheets
            .iter()
            .find(|s| s.id == self.selected_sheet)
        else {
            ui.label("Selecione uma prancha no mapa Pranchas");
            return;
        };
        ui.heading(format!("Prancha {} — {}", sheet.number, sheet.title));
        ui.small(format!("{:.0} × {:.0} mm", sheet.width_mm, sheet.height_mm));
        let space = ui.available_size();
        let scale = (space.x / sheet.width_mm as f32)
            .min((space.y - 14.0).max(30.0) / sheet.height_mm as f32)
            .max(0.1);
        let target = egui::vec2(
            sheet.width_mm as f32 * scale,
            sheet.height_mm as f32 * scale,
        );
        let (paper, _response) = ui.allocate_exact_size(target, Sense::hover());
        let painter = ui.painter().with_clip_rect(paper);
        painter.rect_filled(paper, 0.0, Color32::WHITE);
        painter.rect_stroke(
            paper,
            0.0,
            Stroke::new(1.0, Color32::DARK_GRAY),
            egui::StrokeKind::Inside,
        );
        let title_y = paper.bottom() - 35.0 * scale;
        painter.line_segment(
            [
                Pos2::new(paper.left() + 12.0 * scale, title_y),
                Pos2::new(paper.right() - 12.0 * scale, title_y),
            ],
            Stroke::new(1.0, Color32::BLACK),
        );
        painter.text(
            Pos2::new(paper.left() + 18.0 * scale, paper.bottom() - 24.0 * scale),
            egui::Align2::LEFT_TOP,
            format!("{} — {}", sheet.number, self.project.name),
            egui::FontId::proportional(12.0),
            Color32::BLACK,
        );
        if let Some(m) = self.project.workspace.master_for(sheet) {
            let at = |p: [f64; 2]| paper.min + egui::vec2(p[0] as f32 * scale, p[1] as f32 * scale);
            for item in &m.items {
                match item {
                    civil_core::masters::MasterItem::Text {
                        at: p,
                        size_pt,
                        text,
                    } => {
                        let font = (*size_pt as f32 / 2.83465 * scale).max(0.1);
                        painter.text(
                            at(*p),
                            egui::Align2::LEFT_BOTTOM,
                            civil_core::masters::field_text(text, &self.project, sheet),
                            egui::FontId::proportional(font),
                            Color32::BLACK,
                        );
                    }
                    civil_core::masters::MasterItem::Line { start, end } => {
                        painter
                            .line_segment([at(*start), at(*end)], Stroke::new(1., Color32::BLACK));
                    }
                }
            }
        }
        for place in &sheet.placements {
            let bounds = Rect::from_min_size(
                Pos2::new(
                    paper.left() + place.x_mm as f32 * scale,
                    paper.top() + place.y_mm as f32 * scale,
                ),
                egui::vec2(
                    place.width_mm as f32 * scale,
                    place.height_mm as f32 * scale,
                ),
            );
            painter.rect_stroke(
                bounds,
                0.0,
                Stroke::new(1.0, Color32::GRAY),
                egui::StrokeKind::Inside,
            );
            let Some(saved) = self
                .project
                .workspace
                .saved_views
                .iter()
                .find(|v| v.id == place.saved_view_id)
            else {
                continue;
            };
            painter.text(
                bounds.left_top() + egui::vec2(5.0, 4.0),
                egui::Align2::LEFT_TOP,
                &saved.title,
                egui::FontId::proportional(10.0),
                Color32::DARK_GRAY,
            );
            let Ok(draw) = technical::styled_view(&self.project, saved) else {
                continue;
            };
            let Some((min, max)) = draw.bounds() else {
                continue;
            };
            let w = (max[0] - min[0]).max(0.05);
            let h = (max[1] - min[1]).max(0.05);
            let Some(vp) = self
                .project
                .workspace
                .viewpoints
                .iter()
                .find(|v| v.id == saved.viewpoint_id)
            else {
                continue;
            };
            let is3d = vp.kind == ViewpointKind::ThreeD;
            let Ok(print_scale) = PrintScale::parse(&saved.scale) else {
                continue;
            };
            let factor = if is3d {
                ((bounds.width() - 16.0) / w as f32).min((bounds.height() - 32.0) / h as f32)
            } else {
                // paper pixels per mm * drawing paper millimetres per model metre
                let pixels_per_paper_mm = scale;
                (print_scale.paper_mm_from_model_m(1.0) as f32) * pixels_per_paper_mm
            };
            let center = Pos2::new(bounds.center().x, bounds.center().y + 7.0);
            let cx = (min[0] + max[0]) * 0.5;
            let cy = (min[1] + max[1]) * 0.5;
            let model_to_screen = |p: [f64; 2]| {
                Pos2::new(
                    center.x + ((p[0] - cx) as f32) * factor,
                    center.y - ((p[1] - cy) as f32) * factor,
                )
            };
            let drawing_painter = painter.with_clip_rect(bounds);
            self.toolbox
                .paint_images(&self.project, &draw, &drawing_painter, model_to_screen);
            let color = match saved.graphics.preset {
                GraphicPreset::Monochrome => Color32::BLACK,
                GraphicPreset::Technical => Color32::from_rgb(
                    saved.graphics.line_rgb[0],
                    saved.graphics.line_rgb[1],
                    saved.graphics.line_rgb[2],
                ),
                GraphicPreset::Conceptual => Color32::from_rgb(40, 92, 135),
            };
            if vp.kind == ViewpointKind::Section {
                let hatch_spacing_m =
                    saved.graphics.hatch_spacing_mm * print_scale.denominator / 1000.0;
                let hatch =
                    technical::section_hatches(&draw, saved.graphics.hatch, hatch_spacing_m);
                for line in hatch.iter().take(3000) {
                    drawing_painter.line_segment(
                        [model_to_screen(line.start), model_to_screen(line.end)],
                        Stroke::new(0.7, Color32::GRAY),
                    );
                }
            }
            for line in &draw.lines {
                drawing_painter.line_segment(
                    [model_to_screen(line.start), model_to_screen(line.end)],
                    Stroke::new(
                        (saved.graphics.line_width_mm as f32 * scale).max(0.6),
                        color,
                    ),
                );
            }
            for (pos, text, _) in &draw.labels {
                drawing_painter.text(
                    model_to_screen(*pos),
                    egui::Align2::CENTER_CENTER,
                    text,
                    egui::FontId::proportional((2.82 * scale).max(6.)),
                    color,
                );
            }
            if !is3d && saved.graphics.auto_dimensions {
                for dim in technical::derived_dimensions(&self.project, vp)
                    .iter()
                    .take(80)
                {
                    let a = model_to_screen(dim.start);
                    let b = model_to_screen(dim.end);
                    let d = b - a;
                    let norm = d.length().max(1.0);
                    let offset = egui::vec2(d.y / norm, -d.x / norm) * 6.0 * scale;
                    let da = a + offset;
                    let db = b + offset;
                    drawing_painter.line_segment([da, db], Stroke::new(0.8, Color32::BLACK));
                    drawing_painter.line_segment([a, da], Stroke::new(0.7, Color32::DARK_GRAY));
                    drawing_painter.line_segment([b, db], Stroke::new(0.7, Color32::DARK_GRAY));
                    let mid = Pos2::new((da.x + db.x) * 0.5, (da.y + db.y) * 0.5);
                    drawing_painter.text(
                        mid,
                        egui::Align2::CENTER_BOTTOM,
                        dim.label(),
                        egui::FontId::proportional(8.0),
                        Color32::BLACK,
                    );
                }
            }
            if !is3d
                && (w as f32 * factor > bounds.width() - 12.0
                    || h as f32 * factor > bounds.height() - 22.0)
            {
                drawing_painter.text(
                    bounds.left_bottom() - egui::vec2(-6.0, 17.0),
                    egui::Align2::LEFT_BOTTOM,
                    "A vista não cabe na escala selecionada",
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(190, 52, 42),
                );
            }
        }
    }

    fn draw_viewport(&mut self, ui: &mut egui::Ui) {
        if self.author.is_none()
            && self.rectangle.is_none()
            && !self.cad.open
            && self
                .project
                .workspace
                .viewpoints
                .iter()
                .any(|v| v.id == self.active_viewpoint && v.kind == ViewpointKind::FloorPlan)
            && self
                .project
                .elements
                .iter()
                .any(|e| e.level_id() == self.active_level)
        {
            self.begin_author(author::Mode::Select);
        }
        if self.draw_author(ui) {
            return;
        }
        if self.draw_rectangle_tool(ui) {
            return;
        }
        let size = ui.available_size().max(Vec2::new(100.0, 100.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(25, 30, 37));
        if let Some(kind) = self
            .project
            .workspace
            .viewpoints
            .iter()
            .find(|v| v.id == self.active_viewpoint)
            .map(|v| v.kind)
            && kind != ViewpointKind::ThreeD
        {
            self.flat_viewport(ui, rect, &response, &painter, kind);
            if kind == ViewpointKind::FloorPlan {
                self.welcome(ui, rect);
            }
            return;
        }
        if response.double_clicked() && self.cad.pull.is_none() {
            self.frame_model();
        }
        let camera = self.project.workspace.camera.clone();
        let w = rect.width() as f64;
        let h = rect.height() as f64;
        let to_pos = |xy: [f64; 2]| -> Pos2 {
            Pos2::new(rect.left() + xy[0] as f32, rect.top() + xy[1] as f32)
        };

        for n in -15..=15 {
            let k = n as f64;
            let gray = if n == 0 {
                Color32::from_rgb(88, 98, 108)
            } else {
                Color32::from_rgb(49, 58, 68)
            };
            let line = (
                camera.project([-15.0, k, 0.0], w, h),
                camera.project([15.0, k, 0.0], w, h),
            );
            if let (Some(a), Some(b)) = line {
                painter.line_segment([to_pos(a), to_pos(b)], Stroke::new(1.0, gray));
            }
            let line = (
                camera.project([k, -15.0, 0.0], w, h),
                camera.project([k, 15.0, 0.0], w, h),
            );
            if let (Some(a), Some(b)) = line {
                painter.line_segment([to_pos(a), to_pos(b)], Stroke::new(1.0, gray));
            }
        }
        for (to, color) in [
            ([4.0, 0.0, 0.0], Color32::from_rgb(218, 93, 92)),
            ([0.0, 4.0, 0.0], Color32::from_rgb(93, 182, 103)),
            ([0.0, 0.0, 4.0], Color32::from_rgb(103, 155, 229)),
        ] {
            if let (Some(origin), Some(dest)) = (
                camera.project([0.0, 0.0, 0.0], w, h),
                camera.project(to, w, h),
            ) {
                painter.line_segment([to_pos(origin), to_pos(dest)], Stroke::new(2.5, color));
            }
        }

        for edge in documentation::legacy_wireframe(&self.project) {
            if let (Some(a), Some(b)) = (
                camera.project(edge.start, w, h),
                camera.project(edge.end, w, h),
            ) {
                painter.line_segment(
                    [to_pos(a), to_pos(b)],
                    Stroke::new(1.4, Color32::from_rgb(225, 226, 231)),
                );
            }
        }
        self.cad.draw_solids(
            &mut self.project,
            rect,
            &painter,
            &response,
            self.orbit_tool,
            &mut self.status,
        );
        let mut marker_bounds: Vec<(String, ScreenBounds)> = Vec::new();
        if self.show_markers && self.cad.pull.is_none() {
            for view in &self.project.workspace.viewpoints {
                if let Some(xy) = camera.project(view.marker, w, h) {
                    let point = to_pos(xy);
                    if rect.contains(point) {
                        let selected = self.selected_markers.contains(&view.id);
                        painter.circle_filled(
                            point,
                            if selected { 7.0 } else { 4.5 },
                            if selected {
                                Color32::YELLOW
                            } else {
                                Color32::from_rgb(102, 205, 217)
                            },
                        );
                        marker_bounds.push((
                            view.id.clone(),
                            ScreenBounds::from_points(
                                [xy[0] - 5.0, xy[1] - 5.0],
                                [xy[0] + 5.0, xy[1] + 5.0],
                            ),
                        ));
                    }
                }
            }
        }
        // Camera gestures: Shift+middle or right drag -> orbit; middle -> pan.
        // Left drag -> CAD window/crossing selection, unless Orbit tool is activated.
        let mods = ui.input(|input| input.modifiers);
        if response.dragged_by(PointerButton::Secondary)
            || (response.dragged_by(PointerButton::Middle) && mods.shift)
            || (response.dragged_by(PointerButton::Primary) && self.orbit_tool)
        {
            let delta = ui.input(|i| i.pointer.delta());
            self.project
                .workspace
                .camera
                .orbit(delta.x as f64, delta.y as f64);
        } else if response.dragged_by(PointerButton::Middle) {
            let delta = ui.input(|i| i.pointer.delta());
            self.project
                .workspace
                .camera
                .pan(delta.x as f64, delta.y as f64, h);
        }

        if response.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy.abs() > 0.01 {
                self.project.workspace.camera.zoom((dy / 140.0) as f64);
            }
        }
        if self.show_markers && !self.orbit_tool && self.cad.pull.is_none() {
            if response.drag_started_by(PointerButton::Primary) {
                self.drag_start = response.interact_pointer_pos();
                self.drag_end = self.drag_start;
            }
            if response.dragged_by(PointerButton::Primary) {
                self.drag_end = response.interact_pointer_pos();
            }
            if response.drag_stopped_by(PointerButton::Primary) {
                if let (Some(a), Some(b)) = (self.drag_start, self.drag_end) {
                    let local =
                        |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
                    self.selected_markers = select_projected(
                        local(a),
                        local(b),
                        marker_bounds.iter().map(|(id, b)| (id.as_str(), *b)),
                    );
                    self.status = format!(
                        "{} ponto(s) de vista selecionado(s)",
                        self.selected_markers.len()
                    );
                }
                self.drag_start = None;
                self.drag_end = None;
            }
            if response.clicked_by(PointerButton::Primary)
                && let Some(p) = response.interact_pointer_pos()
            {
                let local = [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
                self.selected_markers = marker_bounds
                    .iter()
                    .filter(|(_, b)| b.intersects(ScreenBounds::from_points(local, local)))
                    .map(|(id, _)| id.clone())
                    .collect();
            }
        }

        if let (Some(a), Some(b)) = (self.drag_start, self.drag_end) {
            let selection = Rect::from_two_pos(a, b);
            let mode = selection_mode(a.x as f64, b.x as f64);
            let color = match mode {
                SelectionMode::Window => Color32::from_rgb(79, 168, 245),
                SelectionMode::Crossing => Color32::from_rgb(109, 203, 145),
            };
            painter.rect_filled(selection, 0.0, color.gamma_multiply(0.13));
            painter.rect_stroke(
                selection,
                0.0,
                Stroke::new(1.0, color),
                egui::StrokeKind::Inside,
            );
        }
        if self.cad.pull.is_none() {
            self.welcome(ui, rect);
        }
    }
}

fn csv_cell(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}
fn schedule_csv(project: &Project, kind: ScheduleKind) -> String {
    let mut out = String::new();
    match kind {
        ScheduleKind::Levels => {
            out.push_str("id;nome;cota_m\n");
            for level in &project.levels {
                out.push_str(&format!(
                    "{};{};{}\n",
                    csv_cell(&level.id),
                    csv_cell(&level.name),
                    level.elevation_m
                ));
            }
        }
        ScheduleKind::Elements => {
            out.push_str("id;tipo;pavimento\n");
            for element in &project.elements {
                let kind = match element {
                    civil_core::Element::Sketch(s) => match s.kind {
                        civil_core::sketch::Kind::Line => "linha",
                        civil_core::sketch::Kind::Arc => "arco",
                        civil_core::sketch::Kind::Face => "face",
                    },
                    civil_core::Element::Part(p) => p.tool.name(),
                    civil_core::Element::Wall(_) => "wall",
                    civil_core::Element::Slab(_) => "slab",
                    civil_core::Element::Extrusion(_) => "extrusion",
                };
                out.push_str(&format!(
                    "{};{};{}\n",
                    csv_cell(element.id()),
                    csv_cell(kind),
                    csv_cell(element.level_id())
                ));
            }
        }
        ScheduleKind::Walls => {
            out.push_str("id;classificação;pavimento;comprimento_eixo_m;altura_m;espessura_inicial_m;espessura_final_m;aberturas;volume_modelado_m3\n");
            for e in &project.elements {
                if let civil_core::Element::Wall(w) = e {
                    let h = project.wall_height(w).unwrap_or(w.height_m);
                    out.push_str(&format!(
                        "{};{};{};{:.4};{:.4};{:.4};{:.4};{};{:.6}\n",
                        csv_cell(&w.id),
                        csv_cell(&w.classification),
                        csv_cell(&w.level_id),
                        w.length_m(),
                        h,
                        w.thickness_m,
                        w.end_thickness.unwrap_or(w.thickness_m),
                        w.openings.len(),
                        w.volume_m3(h)
                    ));
                }
            }
        }
        ScheduleKind::Views => {
            out.push_str("id;nome;ponto_de_vista;escala\n");
            for view in &project.workspace.saved_views {
                out.push_str(&format!(
                    "{};{};{};{}\n",
                    csv_cell(&view.id),
                    csv_cell(&view.title),
                    csv_cell(&view.viewpoint_id),
                    csv_cell(&view.scale)
                ));
            }
        }
    }
    out
}

impl eframe::App for StudioApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        self.top_bar(root);
        if self.navigator_visible {
            self.navigator(root);
        }
        if self.preview_sheet
            || !self
                .project
                .workspace
                .viewpoints
                .iter()
                .any(|v| v.id == self.active_viewpoint && v.kind == ViewpointKind::ThreeD)
        {
            self.cad.pull = None;
        }

        if self.preview_sheet
            || self
                .rectangle
                .as_ref()
                .is_some_and(|t| t.level != self.active_level || t.view != self.active_viewpoint)
        {
            self.rectangle = None;
        }
        egui::Panel::bottom("status").show(root, |ui| {
            ui.add(egui::Label::new(&self.status).truncate())
                .on_hover_text(&self.status);
        });
        egui::CentralPanel::default().show(root, |ui| {
            self.canvas_header(ui);
            if self.preview_sheet {
                self.draw_sheet_preview(ui)
            } else {
                self.draw_viewport(ui)
            }
        });
        self.toolbox_windows(&ctx);
        self.master_window(&ctx);
        self.organizer_window(&ctx);
        self.wall_editor_window(&ctx);
        self.project_info_window(&ctx);
        if self.help_open {
            self.show_guide(&ctx);
        }
        self.cad.panel(
            &ctx,
            &mut self.project,
            &self.active_level,
            &mut self.status,
        );
        self.document_window(&ctx);
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Civil Craft",
        options,
        Box::new(|cc| {
            studio::theme(&cc.egui_ctx);
            let mut app = StudioApp::default();
            app.new_project();
            Ok(Box::new(app))
        }),
    )
}
