//! The start screen shown at launch: a header image, quick ways to start
//! (new, demo, open), recent projects and links. Also the recent-projects
//! list it shares with File → Open Recent.

use std::path::{Path, PathBuf};

use eframe::egui;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, vec2};
use serde::{Deserialize, Serialize};
use umber_ui::{LibraryAction, theme};

use crate::Umber;
use crate::document::DocAction;

pub const STORAGE_RECENT: &str = "recent_projects";
pub const STORAGE_START: &str = "start_screen";
const MAX_RECENT: usize = 10;
const WIDTH: f32 = 680.0;
/// The header image is 1440 × 600 (2.4 : 1).
const HEADER_H: f32 = WIDTH / 2.4;

/// Most recently opened or saved projects, newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentProjects(pub Vec<PathBuf>);

impl RecentProjects {
    pub fn push(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.0.retain(|p| !same_path(p, &path));
        self.0.insert(0, path);
        self.0.truncate(MAX_RECENT);
    }

    pub fn remove(&mut self, path: &Path) {
        self.0.retain(|p| !same_path(p, path));
    }
}

/// Paths are compared case-insensitively on Windows.
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) { a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) } else { a == b }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct StartPrefs {
    pub show_on_startup: bool,
}

impl Default for StartPrefs {
    fn default() -> Self {
        Self { show_on_startup: true }
    }
}

pub struct StartScreen {
    pub open: bool,
    pub prefs: StartPrefs,
    header: Option<egui::TextureHandle>,
}

impl StartScreen {
    pub fn new(prefs: StartPrefs, open: bool) -> Self {
        Self { open, prefs, header: None }
    }

    fn header(&mut self, ctx: &egui::Context) -> Option<&egui::TextureHandle> {
        if self.header.is_none() {
            let img = image::load_from_memory(include_bytes!("../assets/splash.jpg")).ok()?.into_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            self.header = Some(ctx.load_texture("start screen header", color, egui::TextureOptions::LINEAR));
        }
        self.header.as_ref()
    }
}

enum StartAction {
    Doc(DocAction),
    OpenMesh,
    ImportFolder,
    Forget(PathBuf),
}

#[derive(Clone, Copy)]
enum Icon {
    Page,
    Logo,
    Folder,
    Mesh,
    Plus,
}

/// Draws a small line icon centred in `r`.
fn paint_icon(p: &egui::Painter, r: egui::Rect, icon: Icon, color: Color32) {
    let s = Stroke::new(1.4, color);
    let c = r.center();
    let at = |x: f32, y: f32| c + vec2(x, y);
    match icon {
        Icon::Page => {
            p.line(vec![at(-5.0, -7.0), at(2.0, -7.0), at(6.0, -3.0), at(6.0, 7.0), at(-5.0, 7.0), at(-5.0, -7.0)], s);
            p.line(vec![at(2.0, -7.0), at(2.0, -3.0), at(6.0, -3.0)], s);
        }
        Icon::Logo => crate::draw_logo(p, egui::Rect::from_center_size(c, vec2(16.0, 16.0))),
        Icon::Folder => {
            p.line(vec![at(-7.0, -5.0), at(-2.0, -5.0), at(0.0, -3.0), at(7.0, -3.0), at(7.0, 6.0), at(-7.0, 6.0), at(-7.0, -5.0)], s);
        }
        Icon::Mesh => {
            let pts: Vec<_> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_3 * i as f32 + std::f32::consts::FRAC_PI_6;
                    at(7.0 * a.cos(), 7.0 * a.sin())
                })
                .collect();
            p.add(egui::Shape::closed_line(pts, s));
            p.line(vec![at(0.0, 0.0), at(0.0, 7.0)], s);
            p.line(vec![at(0.0, 0.0), at(-6.06, -3.5)], s);
            p.line(vec![at(0.0, 0.0), at(6.06, -3.5)], s);
        }
        Icon::Plus => {
            p.line_segment([at(-6.0, 0.0), at(6.0, 0.0)], s);
            p.line_segment([at(0.0, -6.0), at(0.0, 6.0)], s);
        }
    }
}

/// A full-width clickable row: icon, label and an optional muted detail on
/// the right. Always senses clicks (so dimmed rows keep their context menu).
fn row(ui: &mut egui::Ui, icon: Icon, label: &str, detail: Option<&str>, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter_at(rect);
    let hot = enabled && resp.hovered();
    if hot {
        p.rect_filled(rect, 5.0, theme::BG3);
    }
    let fg = if !enabled {
        theme::MUTED
    } else if hot {
        theme::TEXT
    } else {
        Color32::from_rgb(0xD0, 0xD4, 0xDA)
    };
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), vec2(18.0, 18.0));
    paint_icon(&p, icon_rect, icon, if hot { theme::SKY } else if enabled { theme::DIM } else { theme::MUTED });
    let font = egui::FontId::proportional(14.0);
    let x = rect.left() + 36.0;
    let mut right = rect.right() - 8.0;
    if let Some(d) = detail {
        // Detail gets at most 45% of the row, truncated from the left.
        let max = rect.width() * 0.45;
        let mut job = egui::text::LayoutJob::simple_singleline(d.to_string(), egui::FontId::proportional(12.0), theme::MUTED);
        job.wrap = egui::text::TextWrapping { max_width: max, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let w = g.size().x;
        p.galley(egui::pos2(right - w, rect.center().y - g.size().y / 2.0), g, theme::MUTED);
        right -= w + 12.0;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font, fg);
    job.wrap = egui::text::TextWrapping { max_width: (right - x).max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let g = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// The folder a recent project is in, shortened to its last two parts.
fn short_folder(p: &Path) -> String {
    let Some(dir) = p.parent() else { return String::new() };
    let parts: Vec<_> = dir.components().rev().take(2).collect();
    let tail: PathBuf = parts.into_iter().rev().collect();
    if dir.components().count() > 2 { format!("…{}{}", std::path::MAIN_SEPARATOR, tail.display()) } else { dir.display().to_string() }
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().strong().color(theme::MUTED));
    ui.add_space(2.0);
}

impl Umber {
    pub fn start_screen(&mut self, ctx: &egui::Context) {
        if !self.start.open {
            return;
        }
        let mut action = None;
        let frame = Frame::new()
            .fill(theme::BG1)
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(CornerRadius::same(10))
            .shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(140) });
        let header = self.start.header(ctx).cloned();
        let response = egui::Modal::new(egui::Id::unique("start_screen"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(130))
            .show(ctx, |ui| {
                ui.set_width(WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                self.start_header(ui, header.as_ref());
                Frame::new().inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 8 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.columns(2, |cols| {
                        let ui = &mut cols[0];
                        heading(ui, "NEW");
                        if row(ui, Icon::Page, "Empty Project", None, true).clicked() {
                            action = Some(StartAction::Doc(DocAction::New));
                        }
                        if row(ui, Icon::Logo, "Demo Project", None, true)
                            .on_hover_text("A layered metal material to explore")
                            .clicked()
                        {
                            action = Some(StartAction::Doc(DocAction::OpenDemo));
                        }
                        ui.add_space(12.0);
                        heading(ui, "OPEN");
                        if row(ui, Icon::Folder, "Open Project…", None, true).clicked() {
                            action = Some(StartAction::Doc(DocAction::Open(None)));
                        }
                        if row(ui, Icon::Mesh, "Open Mesh…", None, true).clicked() {
                            action = Some(StartAction::OpenMesh);
                        }
                        if row(ui, Icon::Plus, "Import Material Folder…", None, true).clicked() {
                            action = Some(StartAction::ImportFolder);
                        }

                        let ui = &mut cols[1];
                        heading(ui, "RECENT PROJECTS");
                        if self.recent.0.is_empty() {
                            ui.label(RichText::new("Projects you save or open show up here.").color(theme::MUTED));
                        }
                        for p in self.recent.0.iter().take(8) {
                            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            let exists = p.is_file();
                            let detail = if exists { short_folder(p) } else { "missing".into() };
                            let tip = if exists {
                                p.display().to_string()
                            } else {
                                format!("{}\nNot found. Right-click to remove it from the list.", p.display())
                            };
                            let r = row(ui, Icon::Page, &name, Some(&detail), exists).on_hover_text(tip);
                            if exists && r.clicked() {
                                action = Some(StartAction::Doc(DocAction::Open(Some(p.clone()))));
                            }
                            r.context_menu(|ui| {
                                if ui.button("Remove from list").clicked() {
                                    action = Some(StartAction::Forget(p.clone()));
                                }
                            });
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                Frame::new().inner_margin(Margin { left: 20, right: 20, top: 6, bottom: 12 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.start.prefs.show_on_startup, RichText::new("Show on startup").color(theme::DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            ui.hyperlink_to(RichText::new("ambientCG").color(theme::DIM), "https://ambientcg.com");
                            ui.hyperlink_to(RichText::new("Poly Haven").color(theme::DIM), "https://polyhaven.com");
                            ui.label(RichText::new("Free CC0 assets:").color(theme::MUTED));
                        });
                    });
                });
            });
        if response.should_close() {
            self.start.open = false;
        }
        let Some(action) = action else { return };
        match action {
            StartAction::Forget(p) => {
                self.recent.remove(&p);
                return; // keep the start screen open
            }
            StartAction::Doc(d) => self.pending_doc = Some(d),
            StartAction::OpenMesh => self.open_mesh_dialog(),
            StartAction::ImportFolder => self.handle_library_action(LibraryAction::ImportFolder),
        }
        self.start.open = false;
    }

    /// The image with the logo, tagline and version over it.
    fn start_header(&self, ui: &mut egui::Ui, texture: Option<&egui::TextureHandle>) {
        let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, HEADER_H), Sense::hover());
        let painter = ui.painter_at(rect);
        let top = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        match texture {
            Some(t) => {
                egui::Image::new(t).corner_radius(top).paint_at(ui, rect);
            }
            None => {
                painter.rect_filled(rect, top, theme::BG0);
            }
        }
        // Darken the bottom so the text reads over the grass.
        let mut mesh = egui::Mesh::default();
        let fade = rect.top() + rect.height() * 0.55;
        let (clear, dark) = (Color32::TRANSPARENT, Color32::from_black_alpha(190));
        mesh.colored_vertex(egui::pos2(rect.left(), fade), clear);
        mesh.colored_vertex(egui::pos2(rect.right(), fade), clear);
        mesh.colored_vertex(rect.right_bottom(), dark);
        mesh.colored_vertex(rect.left_bottom(), dark);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(mesh);

        let pad = 20.0;
        let logo = egui::Rect::from_min_size(egui::pos2(rect.left() + pad, rect.bottom() - pad - 34.0), vec2(34.0, 34.0));
        crate::draw_logo(&painter, logo);
        let x = logo.right() + 12.0;
        let title = egui::FontId::proportional(24.0);
        painter.text(egui::pos2(x, logo.top() - 4.0), egui::Align2::LEFT_TOP, "Umber", title, theme::TEXT);
        painter.text(
            egui::pos2(x, logo.bottom() + 2.0),
            egui::Align2::LEFT_BOTTOM,
            "Free, open-source 3D texturing",
            egui::FontId::proportional(13.0),
            theme::DIM,
        );
        painter.text(
            rect.right_bottom() + vec2(-pad, -pad),
            egui::Align2::RIGHT_BOTTOM,
            format!("v{}", env!("CARGO_PKG_VERSION")),
            egui::FontId::proportional(13.0),
            theme::DIM,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_moves_to_front_and_caps() {
        let mut r = RecentProjects::default();
        let root = std::env::temp_dir();
        for i in 0..12 {
            r.push(&root.join(format!("p{i}.umber")));
        }
        assert_eq!(r.0.len(), MAX_RECENT);
        assert_eq!(r.0[0], root.join("p11.umber"));
        r.push(&root.join("p5.umber"));
        assert_eq!(r.0[0], root.join("p5.umber"));
        assert_eq!(r.0.iter().filter(|p| p.ends_with("p5.umber")).count(), 1);
        r.remove(&root.join("p5.umber"));
        assert!(!r.0.iter().any(|p| p.ends_with("p5.umber")));
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.starts_with('['));
        assert_eq!(serde_json::from_str::<RecentProjects>(&json).unwrap(), r);
    }

    #[test]
    fn header_image_decodes() {
        let img = image::load_from_memory(include_bytes!("../assets/splash.jpg")).unwrap();
        assert_eq!((img.width(), img.height()), (1440, 600));
    }
}
