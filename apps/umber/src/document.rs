//! New / Open / Save for `.umber` projects, and tracking unsaved changes.

use std::path::{Path, PathBuf};

use eframe::egui;
use image::RgbaImage;
use umber_core::{Layer, Project};

use crate::Umber;
use crate::project_file::{self, EXTENSION, MeshRef, ProjectFile};

/// File menu and shortcut requests, handled where the frame is available.
#[derive(Clone, Debug, PartialEq)]
pub enum DocAction {
    New,
    OpenDemo,
    /// `None` asks for a file.
    Open(Option<PathBuf>),
    Save,
    SaveAs,
}

/// The project's file and what it looked like when last saved or opened.
pub struct Document {
    pub path: Option<PathBuf>,
    saved_name: String,
    saved_layers: Vec<Layer>,
    saved_paint: u64,
}

impl Document {
    pub fn new(project: &Project, paint_revision: u64) -> Self {
        let mut d = Self { path: None, saved_name: String::new(), saved_layers: Vec::new(), saved_paint: 0 };
        d.mark_saved(project, paint_revision);
        d
    }

    fn mark_saved(&mut self, project: &Project, paint_revision: u64) {
        self.saved_name = project.name.clone();
        self.saved_layers = project.layers.clone();
        self.saved_paint = paint_revision;
    }

    /// Selection changes don't count; layer edits and paint do.
    pub fn is_modified(&self, project: &Project, paint_revision: u64) -> bool {
        self.saved_paint != paint_revision || self.saved_layers != project.layers || self.saved_name != project.name
    }
}

impl Umber {
    pub fn is_modified(&self) -> bool {
        self.doc.is_modified(&self.project, self.view.compositor.paint_revision())
    }

    /// "name", with a `*` when there are unsaved changes.
    pub fn document_title(&self) -> String {
        let star = if self.is_modified() { "*" } else { "" };
        format!("{}{star}", self.project.name)
    }

    pub fn handle_doc_action(&mut self, action: DocAction, frame: &eframe::Frame) {
        match action {
            DocAction::Save => {
                self.save(frame);
            }
            DocAction::SaveAs => {
                self.save_as(frame);
            }
            DocAction::New | DocAction::OpenDemo => {
                if self.confirm_discard(frame) {
                    let project = if action == DocAction::New { Project::new("untitled") } else { Project::demo() };
                    self.replace_project(project, None);
                    self.ui_state.status =
                        if action == DocAction::New { "New project".into() } else { "Opened the demo project".into() };
                }
            }
            DocAction::Open(path) => {
                if !self.confirm_discard(frame) {
                    return;
                }
                let path = path.or_else(|| {
                    rfd::FileDialog::new()
                        .set_title("Open project")
                        .add_filter("Umber project", &[EXTENSION])
                        .pick_file()
                });
                if let Some(p) = path {
                    self.open_project(&p, frame);
                }
            }
        }
    }

    /// Swaps in another project; its paint (if any) is set afterwards.
    fn replace_project(&mut self, project: Project, path: Option<PathBuf>) {
        self.project = project;
        self.view.compositor.clear_paint();
        self.view.end_stroke();
        self.doc = Document::new(&self.project, self.view.compositor.paint_revision());
        self.doc.path = path;
    }

    /// Asks to save unsaved changes. `false` means the user cancelled.
    pub fn confirm_discard(&mut self, frame: &eframe::Frame) -> bool {
        if !self.is_modified() {
            return true;
        }
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Unsaved changes")
            .set_description(format!("Save changes to \"{}\" first?", self.project.name))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match answer {
            rfd::MessageDialogResult::Yes => self.save(frame),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    /// Saves to the current file, or asks for one. `true` when saved.
    pub fn save(&mut self, frame: &eframe::Frame) -> bool {
        match self.doc.path.clone() {
            Some(p) => self.write_project(&p, frame),
            None => self.save_as(frame),
        }
    }

    pub fn save_as(&mut self, frame: &eframe::Frame) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save project")
            .add_filter("Umber project", &[EXTENSION])
            .set_file_name(format!("{}.{EXTENSION}", self.project.name));
        if let Some(dir) = self.doc.path.as_deref().and_then(Path::parent) {
            dialog = dialog.set_directory(dir);
        }
        let Some(mut path) = dialog.save_file() else { return false };
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case(EXTENSION)) {
            path.as_mut_os_string().push(format!(".{EXTENSION}"));
        }
        self.write_project(&path, frame)
    }

    fn write_project(&mut self, path: &Path, frame: &eframe::Frame) -> bool {
        let Some(rs) = frame.wgpu_render_state() else { return false };
        if let Some(stem) = path.file_stem() {
            self.project.name = stem.to_string_lossy().into_owned();
        }
        let comp = &self.view.compositor;
        let size = comp.size();
        let mut paint = Vec::new();
        for id in comp.paint_layers() {
            // Only paint that a layer can still show.
            if !self.project.layer(id).is_some_and(|l| l.mask.has_paint()) {
                continue;
            }
            match comp.read_paint(&rs.device, &rs.queue, id) {
                Ok(px) if px.iter().any(|&b| b != 0) => {
                    paint.push((id, RgbaImage::from_raw(size, size, px).expect("paint size")));
                }
                Ok(_) => {} // never painted (or fully cleared)
                Err(e) => {
                    self.ui_state.status = format!("Could not save: reading paint failed ({e})");
                    return false;
                }
            }
        }
        paint.sort_by_key(|(id, _)| id.0);

        let mut library_folders: Vec<PathBuf> = Vec::new();
        for l in &self.project.layers {
            if let Some(f) = l.texture_set.as_deref().and_then(|id| self.library.folder_of(id)) {
                if !library_folders.contains(f) {
                    library_folders.push(f.clone());
                }
            }
        }
        let painted = paint.len();
        let file = ProjectFile {
            project: self.project.clone(),
            mesh: self.view.mesh.as_ref().map(|m| MeshRef::new(&m.path, path)),
            library_folders,
            paint,
        };
        match project_file::save(path, &file) {
            Ok(()) => {
                self.doc.path = Some(path.to_path_buf());
                self.doc.mark_saved(&self.project, self.view.compositor.paint_revision());
                self.recent.push(path);
                let layers = match painted {
                    0 => String::new(),
                    1 => ", 1 painted layer".into(),
                    n => format!(", {n} painted layers"),
                };
                self.ui_state.status = format!("Saved {}{layers}", path.display());
                true
            }
            Err(e) => {
                self.ui_state.status = format!("Could not save {}: {e}", path.display());
                false
            }
        }
    }

    pub fn open_project(&mut self, path: &Path, frame: &eframe::Frame) {
        let Some(rs) = frame.wgpu_render_state() else { return };
        let file = match project_file::load(path) {
            Ok(f) => f,
            Err(e) => {
                self.ui_state.status = format!("Could not open {}: {e}", path.display());
                return;
            }
        };
        let mut notes: Vec<String> = Vec::new();
        self.replace_project(file.project, Some(path.to_path_buf()));
        self.recent.push(path);

        let size = self.view.compositor.size();
        for (id, img) in file.paint {
            let img = if img.dimensions() == (size, size) {
                img
            } else {
                image::imageops::resize(&img, size, size, image::imageops::FilterType::Triangle)
            };
            if let Err(e) = self.view.compositor.set_paint(&rs.device, &rs.queue, id, img.as_raw()) {
                notes.push(format!("paint for a layer could not be restored ({e})"));
            }
        }

        let mut added = 0;
        for f in file.library_folders {
            if f.is_dir() {
                if self.library.add_folder(f) {
                    added += 1;
                }
            } else {
                notes.push(format!("material folder {} not found", f.display()));
            }
        }
        if added > 0 {
            self.ui_state.library_source = umber_assets::LibrarySource::Imported;
        }

        match file.mesh {
            Some(m) => match m.resolve(path) {
                Some(p) => self.meshes.load(p),
                None => {
                    notes.push(format!("mesh {} not found, showing the sphere", m.path.display()));
                    self.use_sphere(frame);
                }
            },
            None if self.view.mesh.is_some() => self.use_sphere(frame),
            None => {}
        }

        self.doc.mark_saved(&self.project, self.view.compositor.paint_revision());
        self.check_sets_after_scan = true;
        self.ui_state.status = if notes.is_empty() {
            format!("Opened {}", path.display())
        } else {
            format!("Opened {} — {}", path.display(), notes.join("; "))
        };
    }

    /// After opening a project, once the library is scanned, reports texture
    /// sets that no library folder has (moved or deleted downloads).
    pub fn report_missing_sets(&mut self) {
        if !self.check_sets_after_scan || self.library.scanning() {
            return;
        }
        self.check_sets_after_scan = false;
        let mut missing: Vec<&str> = Vec::new();
        for l in &self.project.layers {
            if l.texture_set.as_deref().is_some_and(|id| self.library.get(id).is_none()) {
                missing.push(&l.name);
            }
        }
        if !missing.is_empty() {
            self.ui_state.status = format!(
                "Textures not found in the library for: {} (import their folder again)",
                missing.join(", ")
            );
        }
    }

    /// Asks before closing the window with unsaved changes.
    pub fn handle_close_request(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.confirm_discard(frame) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    /// Keeps the OS window title in step with the project name.
    pub fn update_window_title(&mut self, ctx: &egui::Context) {
        let title = format!("{} — Umber", self.document_title());
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}
