use super::*;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DocumentAction {
    New,
    Open,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    OpenProject,
    OpenFigure,
    SaveProject,
    SavePdf,
}
impl Dialog {
    #[cfg(windows)]
    fn filter(self) -> &'static str {
        match self {
            Self::OpenFigure => {
                "Imagens (PNG, JPEG, TIFF, BMP)\0*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.bmp\0\0"
            }
            Self::SavePdf => "Documento PDF (*.pdf)\0*.pdf\0\0",
            _ => {
                "Projetos Civil Craft (*.bim.json)\0*.bim.json\0Arquivos JSON (*.json)\0*.json\0\0"
            }
        }
    }
}
#[cfg(windows)]
pub(super) fn choose_path(kind: Dialog, suggestion: &str) -> Result<Option<PathBuf>, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let save = matches!(kind, Dialog::SaveProject | Dialog::SavePdf);
    let filter: Vec<u16> = kind.filter().encode_utf16().collect();
    let title: Vec<u16> = match kind {
        Dialog::OpenFigure => "Inserir figura\0",
        Dialog::OpenProject => "Abrir projeto\0",
        Dialog::SaveProject => "Salvar projeto\0",
        Dialog::SavePdf => "Exportar prancha em PDF\0",
    }
    .encode_utf16()
    .collect();
    let extension: Vec<u16> = (if kind == Dialog::OpenFigure {
        "png\0"
    } else if kind == Dialog::SavePdf {
        "pdf\0"
    } else {
        "bim.json\0"
    })
    .encode_utf16()
    .collect();
    let mut buffer = vec![0u16; 32768];
    if save {
        for (slot, c) in buffer.iter_mut().take(32767).zip(suggestion.encode_utf16()) {
            *slot = c;
        }
    }
    // All UTF-16 buffers and the owner window live until the modal call returns.
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let success = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if success == 0 {
        let code = unsafe { CommDlgExtendedError() };
        return if code == 0 {
            Ok(None)
        } else {
            Err(format!(
                "O Windows não conseguiu abrir o seletor de arquivos (código {code})."
            ))
        };
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..len]))))
}

#[cfg(not(windows))]
pub(super) fn choose_path(kind: Dialog, suggestion: &str) -> Result<Option<PathBuf>, String> {
    let mut picker = std::process::Command::new("zenity");
    let save = matches!(kind, Dialog::SaveProject | Dialog::SavePdf);
    picker.args([
        "--file-selection",
        if kind == Dialog::SavePdf {
            "--file-filter=PDF | *.pdf"
        } else {
            "--file-filter=Projetos | *.bim.json *.json"
        },
    ]);
    if save {
        picker.args(["--save", "--confirm-overwrite", "--filename", suggestion]);
    }
    let result = picker
        .output()
        .map_err(|e| format!("Não foi possível abrir o seletor de arquivos: {e}"))?;
    Ok(result
        .status
        .success()
        .then(|| PathBuf::from(String::from_utf8_lossy(&result.stdout).trim_end())))
}

impl StudioApp {
    fn choose_project_path(&mut self, save: bool) -> Option<PathBuf> {
        let suggestion = if self.file_path.is_empty() {
            "Meu projeto.bim.json"
        } else {
            &self.file_path
        };
        choose_path(
            if save {
                Dialog::SaveProject
            } else {
                Dialog::OpenProject
            },
            suggestion,
        )
        .unwrap_or_else(|err| {
            self.status = err;
            None
        })
    }

    pub(super) fn save_project(&mut self) -> bool {
        if self.file_path.is_empty() {
            return self.save_project_as();
        }
        self.save_to(&PathBuf::from(&self.file_path))
    }

    pub(super) fn save_project_as(&mut self) -> bool {
        self.choose_project_path(true)
            .is_some_and(|path| self.save_to(&path))
    }

    fn save_to(&mut self, path: &Path) -> bool {
        use std::io::Write;
        let result = self.project.validate().and_then(|_| {
            let dir = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            serde_json::to_writer_pretty(&mut file, &self.project).map_err(|e| e.to_string())?;
            file.flush()
                .and_then(|_| file.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            file.persist(path).map_err(|e| e.to_string())?;
            Ok(())
        });
        match result {
            Ok(()) => {
                self.file_path = path.to_string_lossy().into_owned();
                self.saved_snapshot = self.project.clone();
                self.status = format!("Projeto salvo em {}", path.display());
                true
            }
            Err(err) => {
                self.status = format!("Erro ao salvar o projeto: {err}");
                false
            }
        }
    }

    pub(super) fn open_from(&mut self, path: &Path) {
        let result = fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|text| serde_json::from_str::<Project>(&text).map_err(|e| e.to_string()))
            .and_then(|mut project| {
                if project.workspace.viewpoints.is_empty() {
                    project.workspace = Workspace::new_project(&project.levels);
                }
                project.validate()?;
                Ok(project)
            });
        match result {
            Ok(project) => {
                self.replace_project(project);
                self.file_path = path.to_string_lossy().into_owned();
                self.status = format!("Projeto aberto em {}", path.display());
            }
            Err(err) => self.status = format!("Não foi possível abrir o projeto: {err}"),
        }
    }

    pub(super) fn request_document(&mut self, action: DocumentAction) {
        // Navigation and IDs consumed by undone edits should not trigger a prompt.
        self.saved_snapshot.workspace.next_id = self.project.workspace.next_id;
        self.saved_snapshot.workspace.camera = self.project.workspace.camera.clone();
        self.saved_snapshot
            .workspace
            .active_viewpoint
            .clone_from(&self.project.workspace.active_viewpoint);
        if self.project != self.saved_snapshot {
            self.pending_document = Some(action);
        } else {
            self.perform_document(action);
        }
    }
    fn perform_document(&mut self, action: DocumentAction) {
        match action {
            DocumentAction::New => self.new_project(),
            DocumentAction::Open => {
                if let Some(path) = self.choose_project_path(false) {
                    self.open_from(&path)
                }
            }
            DocumentAction::Close => self.allow_close = true,
        }
    }

    pub(super) fn document_window(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            self.request_document(DocumentAction::Close);
            if !self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        if let Some(action) = self.pending_document {
            let modal = egui::Modal::new(egui::Id::unique("save_changes")).show(ctx, |ui| {
                ui.heading("Salvar as alterações?");
                ui.label(&self.project.name);
                if self.status.starts_with("Erro ao salvar") {
                    ui.colored_label(ui.visuals().error_fg_color, &self.status);
                }
                ui.horizontal(|ui| {
                    if ui.button("Salvar").clicked() && self.save_project() {
                        self.pending_document = None;
                        self.perform_document(action);
                    }
                    if ui.button("Descartar").clicked() {
                        self.pending_document = None;
                        self.perform_document(action);
                    }
                    if ui.button("Cancelar").clicked() {
                        self.pending_document = None;
                    }
                });
            });
            if modal.should_close() {
                self.pending_document = None;
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canceled_and_failed_document_changes_keep_work() {
        let mut app = StudioApp::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Casa.bim.json");
        app.story_name = "Cobertura".into();
        app.add_story();
        app.switch_canvas(ViewpointKind::FloorPlan);
        let plan = app.active_viewpoint.clone();
        let level = app.active_level.clone();
        app.project.name = "Casa".into();
        assert!(app.save_to(&path));
        app.project.name = "Casa revisada".into();
        app.request_document(DocumentAction::New);
        assert!(app.pending_document == Some(DocumentAction::New));
        app.pending_document = None;
        app.open_from(&dir.path().join("ausente"));
        assert_eq!(app.project.name, "Casa revisada");
        assert_eq!(app.file_path, path.to_string_lossy());
        assert!(!app.save_to(dir.path()));
        assert_eq!(app.file_path, path.to_string_lossy());
        assert!(app.save_project());
        app.request_document(DocumentAction::New);
        assert!(app.file_path.is_empty());
        app.open_from(&path);
        assert_eq!(app.active_level, level);
        assert_eq!(app.active_viewpoint, plan);
        assert_eq!(app.project.name, "Casa revisada");
    }
}
