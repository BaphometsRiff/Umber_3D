//! Umber desktop app.
//!
//! Command line (optional):
//!   --library <folder>   add a folder to the imported material library
//!   --apply <name>       once scanned, add the first imported material whose
//!                        name contains <name> as a fill layer
//!   --mesh <file>        open a mesh (.gltf, .glb, .fbx, .obj, or a .zip with one)
//!   --select <name>      select the first layer whose name contains <name>
//!   --view <mode>        viewport channel: lit, albedo, normal, roughness,
//!                        metallic, height, ao or mask
//!   --tool <key>         start with a tool (V select, B paint, E erase, …)
//!   --env <name|file>   light the viewport with an HDRI: a file, or the first
//!                        library environment whose name contains <name>
//!   --project <file>     open a .umber project; if it doesn't exist yet, start
//!                        the demo project with that file as its save target
//!   --export <folder>    once everything has loaded, export textures there
//!   --export-preset <p>  unreal, unity, gltf or separate (default: last used)
//!   <file>               a .umber project or a mesh to open (what Windows
//!                        passes when a file is opened with Umber)

// Release builds are GUI apps: no console window behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod document;
mod environment;
mod export;
mod library;
mod mesh;
mod project_file;
mod start;
mod view;

use std::path::PathBuf;

use eframe::egui;
use egui::{Align, Color32, Frame, Layout, Margin, RichText, Sense, vec2};
use umber_core::{LayerKind, MaterialParams, Project};
use umber_render::{MeshData, Viewport};
use umber_ui::{LibraryAction, Tool, UiState, theme};

use document::{DocAction, Document};
use environment::{EnvLoader, EnvPrefs, STORAGE_ENV};
use export::{ExportPrefs, Exporter, Preset, STORAGE_EXPORT};
use start::{RecentProjects, STORAGE_RECENT, STORAGE_START, StartPrefs, StartScreen};
use library::{Library, LibraryEvent};
use mesh::MeshLoader;
use view::ViewportState;

/// Longest side of textures uploaded for the viewport preview.
const PREVIEW_TEXTURE_SIZE: u32 = 2048;
const STORAGE_FOLDERS: &str = "library_folders";

#[derive(Default)]
struct Args {
    library: Vec<PathBuf>,
    apply: Option<String>,
    env: Option<String>,
    mesh: Option<PathBuf>,
    select: Option<String>,
    view: Option<String>,
    tool: Option<String>,
    project: Option<PathBuf>,
    export: Option<PathBuf>,
    export_preset: Option<String>,
    /// Any argument was given (skips the start screen).
    any: bool,
}

fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        args.any = true;
        match a.as_str() {
            "--library" => args.library.extend(it.next().map(PathBuf::from)),
            "--apply" => args.apply = it.next(),
            "--env" => args.env = it.next(),
            "--mesh" => args.mesh = it.next().map(PathBuf::from),
            "--select" => args.select = it.next(),
            "--view" => args.view = it.next(),
            "--tool" => args.tool = it.next(),
            "--project" => args.project = it.next().map(PathBuf::from),
            "--export" => args.export = it.next().map(PathBuf::from),
            "--export-preset" => args.export_preset = it.next(),
            other if !other.starts_with("--") => {
                let p = PathBuf::from(other);
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(project_file::EXTENSION)) {
                    args.project = Some(p);
                } else if mesh::is_mesh_path(&p) {
                    args.mesh = Some(p);
                } else {
                    log::warn!("ignoring {other}: not a project or mesh");
                }
            }
            other => log::warn!("ignoring unknown argument {other}"),
        }
    }
    args
}

fn main() -> eframe::Result {
    env_logger::init();
    let args = parse_args();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Umber")
        .with_inner_size([1600.0, 920.0])
        .with_min_inner_size([1100.0, 640.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native("Umber", options, Box::new(|cc| Ok(Box::new(Umber::new(cc, args)?))))
}

struct Umber {
    project: Project,
    ui_state: UiState,
    view: ViewportState,
    library: Library,
    meshes: MeshLoader,
    renderer_label: String,
    pending_apply: Option<String>,
    /// `--env` name to pick once the library is scanned.
    pending_env: Option<String>,
    env_loader: EnvLoader,
    /// Set from the menu (no frame access there); handled on the next frame.
    pending_sphere: bool,
    pending_doc: Option<DocAction>,
    doc: Document,
    /// Report texture sets missing from the library once scans finish.
    check_sets_after_scan: bool,
    window_title: String,
    exporter: Exporter,
    /// `--export` folder, and how many frames everything has been ready.
    pending_export: Option<(PathBuf, u32)>,
    start: StartScreen,
    recent: RecentProjects,
}

impl Umber {
    fn new(cc: &eframe::CreationContext<'_>, args: Args) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        theme::apply(&cc.egui_ctx);
        let rs = cc.wgpu_render_state.as_ref().ok_or("Umber needs the wgpu renderer")?;
        let renderer = Viewport::new(&rs.device, &rs.queue);
        let texture_id = rs.renderer.write().register_native_texture(
            &rs.device,
            renderer.color_view(),
            umber_render::wgpu::FilterMode::Linear,
        );
        let info = rs.adapter.get_info();

        let mut folders: Vec<PathBuf> =
            cc.storage.and_then(|s| eframe::get_value(s, STORAGE_FOLDERS)).unwrap_or_default();
        for f in args.library {
            if !folders.contains(&f) {
                folders.push(f);
            }
        }
        let library = Library::new(cc.egui_ctx.clone(), folders);

        let mut ui_state = UiState::default();
        if !library.folders().is_empty() {
            ui_state.library_source = umber_assets::LibrarySource::Imported;
        }

        let mut meshes = MeshLoader::new(cc.egui_ctx.clone());
        if let Some(p) = args.mesh {
            meshes.load(p);
        }

        let mut project = Project::demo();
        let mut view = ViewportState::new(&rs.device, &rs.queue, renderer, texture_id, project.texture_size);

        // Lighting: `--env`, else the environment used last time.
        let prefs: EnvPrefs = cc.storage.and_then(|s| eframe::get_value(s, STORAGE_ENV)).unwrap_or_default();
        view.env = prefs.settings();
        let mut env_loader = EnvLoader::new(cc.egui_ctx.clone());
        let mut pending_env = None;
        match args.env {
            Some(e) if std::path::Path::new(&e).is_file() => env_loader.load(PathBuf::from(e)),
            Some(name) => pending_env = Some(name),
            None => {
                if let Some(p) = prefs.path.filter(|p| p.is_file()) {
                    env_loader.load(p);
                }
            }
        }

        if let Some(q) = args.select.map(|s| s.to_lowercase()) {
            if let Some(l) = project.layers.iter().find(|l| l.name.to_lowercase().contains(&q)) {
                project.selected = Some(l.id);
            }
        }
        if let Some(m) = args.view.map(|s| s.to_lowercase()) {
            match umber_render::ViewMode::ALL.into_iter().find(|v| v.label().to_lowercase() == m) {
                Some(mode) => view.mode = mode,
                None => log::warn!("unknown view mode {m}"),
            }
        }
        if let Some(k) = args.tool.map(|s| s.to_uppercase()) {
            if let Some(t) = Tool::ALL.into_iter().find(|t| t.key() == k) {
                ui_state.tool = t;
            }
        }

        let mut doc = Document::new(&project, view.compositor.paint_revision());
        let mut pending_doc = None;
        if let Some(p) = args.project {
            if p.exists() {
                pending_doc = Some(DocAction::Open(Some(p)));
            } else {
                if let Some(stem) = p.file_stem() {
                    project.name = stem.to_string_lossy().into_owned();
                    doc = Document::new(&project, view.compositor.paint_revision());
                }
                ui_state.status = format!("New project; Ctrl+S saves it to {}", p.display());
                doc.path = Some(p);
            }
        }

        let mut export_prefs: ExportPrefs = cc.storage.and_then(|s| eframe::get_value(s, STORAGE_EXPORT)).unwrap_or_default();
        if let Some(p) = args.export_preset.map(|s| s.to_lowercase()) {
            match Preset::ALL.into_iter().find(|x| format!("{x:?}").to_lowercase() == p) {
                Some(x) => export_prefs.preset = x,
                None => log::warn!("unknown export preset {p}"),
            }
        }

        let start_prefs: StartPrefs = cc.storage.and_then(|s| eframe::get_value(s, STORAGE_START)).unwrap_or_default();

        Ok(Self {
            project,
            ui_state,
            view,
            library,
            meshes,
            renderer_label: format!("wgpu · {:?} · {}", info.backend, info.name),
            pending_apply: args.apply,
            pending_env,
            env_loader,
            pending_sphere: false,
            pending_doc,
            doc,
            check_sets_after_scan: false,
            window_title: String::new(),
            exporter: Exporter::new(cc.egui_ctx.clone(), export_prefs),
            pending_export: args.export.map(|f| (f, 0)),
            start: StartScreen::new(start_prefs.clone(), start_prefs.show_on_startup && !args.any),
            recent: cc.storage.and_then(|s| eframe::get_value(s, STORAGE_RECENT)).unwrap_or_default(),
        })
    }

    fn apply_imported(&mut self, id: &str) {
        if let Some(set) = self.library.get(id) {
            let name = set.display_name.clone();
            self.project.add_textured_layer(&name, id);
            self.ui_state.status = format!("Added texture layer \"{name}\"");
        }
    }

    fn handle_library_action(&mut self, action: LibraryAction) {
        match action {
            LibraryAction::ApplyBuiltin(m) => {
                let params = MaterialParams::new(mid(m.swatch.0, m.swatch.1), m.roughness, m.metallic);
                self.project.add_layer(m.name, LayerKind::Fill, params);
                self.ui_state.status = format!("Added fill layer \"{}\"", m.name);
            }
            LibraryAction::ApplyImported(id) => self.apply_imported(&id),
            LibraryAction::ImportFolder => {
                if let Some(dir) = rfd::FileDialog::new().set_title("Import material folder").pick_folder() {
                    if self.library.add_folder(dir.clone()) {
                        self.ui_state.status = format!("Scanning {}…", dir.display());
                    } else {
                        self.ui_state.status = "That folder is already in the library".into();
                    }
                }
            }
            LibraryAction::RemoveFolder(i) => self.library.remove_folder(i),
            LibraryAction::Rescan => self.library.rescan(),
        }
    }

    /// Applies finished background work: scans, thumbnails, preview textures.
    fn process_library_events(&mut self, frame: &eframe::Frame) {
        for ev in self.library.poll() {
            match ev {
                LibraryEvent::Scanned { folder, count } => {
                    self.ui_state.status = format!("Found {count} materials in {}", folder.display());
                    if let Some(q) = self.pending_apply.take() {
                        match self.library.find(&q) {
                            Some(id) => self.apply_imported(&id),
                            None => {
                                self.ui_state.status = format!("No imported material matches \"{q}\"");
                            }
                        }
                    }
                }
                LibraryEvent::Preview { id, maps } => {
                    let Some(rs) = frame.wgpu_render_state() else { continue };
                    if let Some(err) = self.view.texture_loaded(&rs.device, &rs.queue, id, maps) {
                        self.ui_state.status = err;
                    }
                }
            }
        }
    }

    fn open_mesh_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open mesh")
            .add_filter("Meshes", &["gltf", "glb", "fbx", "obj", "zip"])
            .pick_file()
        {
            self.open_mesh(path);
        }
    }

    fn open_mesh(&mut self, path: PathBuf) {
        self.ui_state.status = format!("Loading {}…", path.display());
        self.meshes.load(path);
    }

    fn use_sphere(&mut self, frame: &eframe::Frame) {
        if let Some(rs) = frame.wgpu_render_state() {
            self.view.set_mesh(&rs.device, &rs.queue, MeshData::uv_sphere(128, 64), None);
        }
        self.ui_state.status = "Showing the preview sphere".into();
    }

    fn process_mesh_events(&mut self, frame: &eframe::Frame) {
        if std::mem::take(&mut self.pending_sphere) {
            self.use_sphere(frame);
        }
        let Some((path, result)) = self.meshes.poll() else { return };
        match result {
            Ok(m) => {
                let (gpu, mut info) = mesh::to_gpu(&m);
                info.path = path;
                let mut msg = format!("Loaded {}", info.summary());
                if !info.notes.is_empty() {
                    msg += &format!("  ({})", info.notes.join("; "));
                }
                self.ui_state.status = msg;
                if let Some(rs) = frame.wgpu_render_state() {
                    self.view.set_mesh(&rs.device, &rs.queue, gpu, Some(info));
                }
            }
            Err(e) => self.ui_state.status = format!("Could not open {}: {e}", path.display()),
        }
    }

    /// Files dropped on the window: folders join the library, meshes open.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            if p.is_dir() {
                if self.library.add_folder(p.clone()) {
                    self.ui_state.library_source = umber_assets::LibrarySource::Imported;
                    self.ui_state.status = format!("Scanning {}…", p.display());
                }
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(project_file::EXTENSION)) {
                self.pending_doc = Some(DocAction::Open(Some(p)));
            } else if mesh::is_mesh_path(&p) {
                self.open_mesh(p);
            } else {
                self.ui_state.status = format!("Can't open {} (drop a mesh, a .umber project or a material folder)", p.display());
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            brand(ui);
            ui.add_space(16.0);
            ui.menu_button("File", |ui| {
                let item = |ui: &mut egui::Ui, label: &str, keys: &str| {
                    ui.add(egui::Button::new(label).shortcut_text(keys)).clicked()
                };
                if item(ui, "New Project", "Ctrl+N") {
                    self.pending_doc = Some(DocAction::New);
                }
                if item(ui, "Open Project…", "Ctrl+O") {
                    self.pending_doc = Some(DocAction::Open(None));
                }
                ui.add_enabled_ui(!self.recent.0.is_empty(), |ui| {
                    ui.menu_button("Open Recent", |ui| {
                        for p in &self.recent.0 {
                            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            let b = ui.add_enabled(p.is_file(), egui::Button::new(name));
                            if b.on_hover_text(p.display().to_string()).clicked() {
                                self.pending_doc = Some(DocAction::Open(Some(p.clone())));
                            }
                        }
                    });
                });
                if ui.button("Open Demo Project").clicked() {
                    self.pending_doc = Some(DocAction::OpenDemo);
                }
                if item(ui, "Save Project", "Ctrl+S") {
                    self.pending_doc = Some(DocAction::Save);
                }
                if item(ui, "Save Project As…", "Ctrl+Shift+S") {
                    self.pending_doc = Some(DocAction::SaveAs);
                }
                ui.separator();
                if ui.button("Open Mesh…").clicked() {
                    self.open_mesh_dialog();
                }
                if ui.add_enabled(self.view.mesh.is_some(), egui::Button::new("Use Preview Sphere")).clicked() {
                    self.pending_sphere = true;
                }
                ui.separator();
                if ui.button("Import Material Folder…").clicked() {
                    self.handle_library_action(LibraryAction::ImportFolder);
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            for m in ["Edit", "View", "Layer", "Material", "Bake"] {
                ui.menu_button(m, |ui| {
                    ui.label(RichText::new("Coming soon").color(theme::MUTED));
                });
            }
            ui.menu_button("Export", |ui| {
                if ui.add(egui::Button::new("Export Textures…").shortcut_text("Ctrl+E")).clicked() {
                    self.exporter.open = true;
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Start Screen").clicked() {
                    self.start.open = true;
                }
                ui.separator();
                ui.hyperlink_to("Poly Haven (CC0 assets)", "https://polyhaven.com");
                ui.hyperlink_to("ambientCG (CC0 assets)", "https://ambientcg.com");
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}  •  Texture Set ({}²)", self.document_title(), self.project.texture_size))
                        .color(theme::MUTED),
                )
                .on_hover_text(match &self.doc.path {
                    Some(p) => p.display().to_string(),
                    None => "Not saved yet".into(),
                });
            });
        });
    }

}

impl Umber {
    /// Tool keys (V, B, E…), [ and ] for brush size, Ctrl+Z to undo a stroke,
    /// Ctrl+N / O / S / Shift+S for projects.
    fn handle_shortcuts(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let doc = ctx.input_mut(|i| {
            use egui::{Key, KeyboardShortcut as K, Modifiers as M};
            [
                (K::new(M::COMMAND | M::SHIFT, Key::S), DocAction::SaveAs),
                (K::new(M::COMMAND, Key::S), DocAction::Save),
                (K::new(M::COMMAND, Key::O), DocAction::Open(None)),
                (K::new(M::COMMAND, Key::N), DocAction::New),
            ]
            .into_iter()
            .find(|(k, _)| i.consume_shortcut(k))
            .map(|(_, a)| a)
        });
        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::E))) {
            self.exporter.open = true;
        }
        if doc.is_some() {
            self.pending_doc = doc;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (tool, smaller, bigger, undo) = ctx.input(|i| {
            let plain = !i.modifiers.command && !i.modifiers.alt;
            let tool = Tool::ALL.into_iter().find(|t| {
                plain && egui::Key::from_name(t.key()).is_some_and(|k| i.key_pressed(k))
            });
            (
                tool,
                i.key_pressed(egui::Key::OpenBracket),
                i.key_pressed(egui::Key::CloseBracket),
                i.modifiers.command && i.key_pressed(egui::Key::Z),
            )
        });
        if let Some(t) = tool {
            self.ui_state.tool = t;
        }
        if smaller {
            self.ui_state.brush_size = (self.ui_state.brush_size / 1.2).max(1.0);
        }
        if bigger {
            self.ui_state.brush_size = (self.ui_state.brush_size * 1.2).min(512.0);
        }
        if undo {
            if let Some(rs) = frame.wgpu_render_state() {
                self.ui_state.status = if self.view.undo_stroke(&rs.device, &rs.queue) {
                    "Undid paint stroke".into()
                } else {
                    "Nothing to undo".into()
                };
            }
        }
    }
}

/// Logo cube (from design/brand/umber-icon.svg) and wordmark.
fn brand(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    draw_logo(ui.painter(), rect);
    ui.label(RichText::new("Umber").strong().size(13.0).color(theme::TEXT));
}

/// The logo cube, fitted into a square `rect`.
fn draw_logo(painter: &egui::Painter, rect: egui::Rect) {
    let s = rect.width() / 88.0;
    let p = |x: f32, y: f32| rect.left_top() + vec2(x * s, y * s);
    let faces: [(&[(f32, f32)], Color32); 6] = [
        (&[(44., 44.), (44., 88.), (6., 66.), (6., 22.)], Color32::from_rgb(0x2A, 0x69, 0xE8)),
        (&[(44., 44.), (82., 22.), (82., 66.), (44., 88.)], Color32::from_rgb(0x0A, 0x96, 0xB2)),
        (&[(44., 0.), (63., 11.), (44., 22.), (25., 11.)], theme::SKY),
        (&[(25., 11.), (44., 22.), (25., 33.), (6., 22.)], theme::INDIGO),
        (&[(63., 11.), (82., 22.), (63., 33.), (44., 22.)], Color32::from_rgb(0x22, 0xD3, 0xEE)),
        (&[(44., 22.), (63., 33.), (44., 44.), (25., 33.)], theme::PINK),
    ];
    for (pts, col) in faces {
        painter.add(egui::Shape::convex_polygon(pts.iter().map(|&(x, y)| p(x, y)).collect(), col, egui::Stroke::NONE));
    }
}

impl eframe::App for Umber {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.process_library_events(frame);
        self.process_mesh_events(frame);
        self.process_env_events(frame);
        self.process_export_events();
        self.run_pending_export(frame);
        self.handle_dropped_files(&ui.ctx().clone());
        self.handle_shortcuts(ui.ctx(), frame);
        if let Some(action) = self.pending_doc.take() {
            self.handle_doc_action(action, frame);
        }
        self.report_missing_sets();
        self.handle_close_request(ui.ctx(), frame);
        self.update_window_title(ui.ctx());
        let bar = |fill| Frame::new().fill(fill).inner_margin(Margin::symmetric(10, 4));

        egui::Panel::top("menu").frame(bar(theme::BG1)).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").frame(bar(theme::BG1)).exact_size(42.0).show(ui, |ui| {
            if umber_ui::toolbar(ui, &mut self.ui_state) {
                self.exporter.open = true;
            }
        });
        egui::Panel::bottom("status").frame(bar(theme::BG1)).exact_size(24.0).show(ui, |ui| {
            let label = match &self.view.mesh {
                Some(m) => format!("{}  •  {}", m.summary(), self.renderer_label),
                None => self.renderer_label.clone(),
            };
            umber_ui::status_bar(ui, &label, &self.project, &self.ui_state);
        });

        let side = Frame::new().fill(theme::BG1).inner_margin(Margin::same(12));
        let action = egui::Panel::left("library")
            .frame(side)
            .default_size(300.0)
            .size_range(240.0..=480.0)
            .show(ui, |ui| umber_ui::library_panel(ui, &mut self.ui_state, &self.library.view()))
            .inner;
        if let Some(action) = action {
            self.handle_library_action(action);
        }

        let texture_info = self
            .project
            .selected
            .and_then(|id| self.project.layers.iter().find(|l| l.id == id))
            .and_then(|l| l.texture_set.as_deref())
            .and_then(|id| self.library.get(id))
            .map(|s| format!("{}  ({})\n{}", s.display_name, s.resolution.as_deref().unwrap_or("?"), s.summary()));
        egui::Panel::right("layers").frame(side).default_size(340.0).size_range(280.0..=520.0).show(ui, |ui| {
            let library = &self.library;
            umber_ui::layers_panel(ui, &mut self.project, &|id| library.thumbnail(id));
            ui.add_space(10.0);
            egui::ScrollArea::vertical().id_salt("props").show(ui, |ui| {
                umber_ui::properties_panel(ui, &mut self.project, &mut self.ui_state, texture_info.as_deref());
            });
        });
        egui::CentralPanel::no_frame().show(ui, |ui| self.viewport_panel(ui, frame));
        self.export_window(&ui.ctx().clone(), frame);
        self.start_screen(&ui.ctx().clone());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_FOLDERS, &self.library.folders());
        let mut prefs = EnvPrefs::default();
        prefs.store(&self.view.env, self.view.env_path.as_deref());
        eframe::set_value(storage, STORAGE_ENV, &prefs);
        eframe::set_value(storage, STORAGE_EXPORT, &self.exporter.prefs);
        eframe::set_value(storage, STORAGE_START, &self.start.prefs);
        eframe::set_value(storage, STORAGE_RECENT, &self.recent);
    }
}

fn mid(a: [u8; 3], b: [u8; 3]) -> [u8; 3] {
    [0, 1, 2].map(|i| ((a[i] as u16 * 2 + b[i] as u16) / 3) as u8)
}
