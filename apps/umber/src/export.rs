//! Texture export: turns the composited maps into image files laid out for a
//! target engine (channel packing, normal convention, naming), and the
//! Export Textures window.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use egui::RichText;
use image::{DynamicImage, ImageBuffer, Luma, Rgb, Rgba};
use serde::{Deserialize, Serialize};
use umber_render::CompositeMaps;
use umber_ui::theme;

use crate::Umber;

pub const STORAGE_EXPORT: &str = "export";

/// Where the exported maps are going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    /// Base colour, DirectX normal, packed ORM, height.
    #[default]
    Unreal,
    /// URP/Built-in Lit: albedo, OpenGL normal, metallic + smoothness, occlusion, height.
    Unity,
    /// glTF 2.0 / Blender / Godot: base colour, OpenGL normal, packed ORM.
    Gltf,
    /// One file per channel, OpenGL normal.
    Separate,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Unreal, Preset::Unity, Preset::Gltf, Preset::Separate];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Unreal => "Unreal Engine",
            Preset::Unity => "Unity (URP / Built-in)",
            Preset::Gltf => "glTF / Blender / Godot",
            Preset::Separate => "Separate maps",
        }
    }

    pub fn maps(self) -> &'static [MapSpec] {
        use Chan::*;
        use MapKind::*;
        const fn m(suffix: &'static str, kind: MapKind) -> MapSpec {
            MapSpec { suffix, kind }
        }
        match self {
            Preset::Unreal => {
                const M: &[MapSpec] = &[
                    m("BC", BaseColor),
                    m("N", Normal { directx: true }),
                    m("ORM", Packed([Ao, Roughness, Metallic, One])),
                    m("H", Height),
                ];
                M
            }
            Preset::Unity => {
                const M: &[MapSpec] = &[
                    m("Albedo", BaseColor),
                    m("Normal", Normal { directx: false }),
                    m("MetallicSmoothness", PackedAlpha([Metallic, Metallic, Metallic, Smoothness])),
                    m("Occlusion", Gray(Ao)),
                    m("Height", Height),
                ];
                M
            }
            Preset::Gltf => {
                const M: &[MapSpec] = &[
                    m("baseColor", BaseColor),
                    m("normal", Normal { directx: false }),
                    m("occlusionRoughnessMetallic", Packed([Ao, Roughness, Metallic, One])),
                ];
                M
            }
            Preset::Separate => {
                const M: &[MapSpec] = &[
                    m("BaseColor", BaseColor),
                    m("Normal", Normal { directx: false }),
                    m("Roughness", Gray(Roughness)),
                    m("Metallic", Gray(Metallic)),
                    m("AO", Gray(Ao)),
                    m("Height", Height),
                ];
                M
            }
        }
    }

    /// File name (without extension) of a map.
    pub fn file_stem(self, name: &str, suffix: &str) -> String {
        match self {
            Preset::Unreal => format!("T_{name}_{suffix}"),
            _ => format!("{name}_{suffix}"),
        }
    }

    /// One-line note shown under the file list.
    fn note(self) -> &'static str {
        match self {
            Preset::Unreal => "Normal is DirectX (green down). ORM: R = AO, G = roughness, B = metallic. Set ORM, N and H to linear (sRGB off).",
            Preset::Unity => "Normal is OpenGL. Metallic in RGB, smoothness (1 − roughness) in alpha.",
            Preset::Gltf => "Normal is OpenGL. ORM: R = AO, G = roughness, B = metallic, as glTF expects.",
            Preset::Separate => "Normal is OpenGL (green up). Base colour is sRGB; the other maps are linear.",
        }
    }
}

/// A single-channel value taken from the composited maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chan {
    Ao,
    Roughness,
    Metallic,
    /// 1 − roughness.
    Smoothness,
    /// Constant white.
    One,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapKind {
    /// sRGB colour, 8-bit RGB.
    BaseColor,
    /// Tangent-space normal, 8-bit RGB.
    Normal { directx: bool },
    /// 8-bit RGB from three channels (the fourth is ignored).
    Packed([Chan; 4]),
    /// 8-bit RGBA from four channels.
    PackedAlpha([Chan; 4]),
    /// 8-bit greyscale.
    Gray(Chan),
    /// 16-bit greyscale; mid grey = flat, black/white = −1/+1.
    Height,
}

#[derive(Clone, Copy, Debug)]
pub struct MapSpec {
    pub suffix: &'static str,
    pub kind: MapKind,
}

fn chan(maps: &CompositeMaps, i: usize, c: Chan) -> u8 {
    let o = &maps.orm[4 * i..4 * i + 3];
    match c {
        Chan::Ao => o[0],
        Chan::Roughness => o[1],
        Chan::Metallic => o[2],
        Chan::Smoothness => 255 - o[1],
        Chan::One => 255,
    }
}

pub fn linear_to_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// Builds one map's image from the composited maps.
pub fn build_map(maps: &CompositeMaps, kind: MapKind) -> DynamicImage {
    let n = maps.size;
    let px = |x: u32, y: u32| (y * n + x) as usize;
    match kind {
        MapKind::BaseColor => {
            // Linear → sRGB through a lookup table over the f16 range we care about.
            let lut: Vec<u8> = (0..=4096).map(|i| linear_to_srgb(i as f32 / 4096.0)).collect();
            let q = |v: f32| lut[(v.clamp(0.0, 1.0) * 4096.0 + 0.5) as usize];
            DynamicImage::ImageRgb8(ImageBuffer::from_fn(n, n, |x, y| {
                let b = maps.base_at(px(x, y));
                Rgb([q(b[0]), q(b[1]), q(b[2])])
            }))
        }
        MapKind::Normal { directx } => DynamicImage::ImageRgb8(ImageBuffer::from_fn(n, n, |x, y| {
            let i = px(x, y);
            let d = |c: u8| c as f32 / 255.0 * 2.0 - 1.0;
            let mut v = [d(maps.normal[4 * i]), d(maps.normal[4 * i + 1]), d(maps.normal[4 * i + 2])];
            // Smaller sizes come from averaged mips: renormalise.
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            v = if len > 1e-4 { v.map(|c| c / len) } else { [0.0, 0.0, 1.0] };
            if directx {
                v[1] = -v[1];
            }
            let e = |c: f32| ((c * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            Rgb([e(v[0]), e(v[1]), e(v[2])])
        })),
        MapKind::Packed(c) => DynamicImage::ImageRgb8(ImageBuffer::from_fn(n, n, |x, y| {
            let i = px(x, y);
            Rgb([chan(maps, i, c[0]), chan(maps, i, c[1]), chan(maps, i, c[2])])
        })),
        MapKind::PackedAlpha(c) => DynamicImage::ImageRgba8(ImageBuffer::from_fn(n, n, |x, y| {
            let i = px(x, y);
            Rgba(c.map(|c| chan(maps, i, c)))
        })),
        MapKind::Gray(c) => DynamicImage::ImageLuma8(ImageBuffer::from_fn(n, n, |x, y| Luma([chan(maps, px(x, y), c)]))),
        MapKind::Height => DynamicImage::ImageLuma16(ImageBuffer::from_fn(n, n, |x, y| {
            let h = maps.base_at(px(x, y))[3];
            Luma([((h * 0.5 + 0.5).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16])
        })),
    }
}

/// Makes a project name safe to use in file names.
pub fn sanitize_name(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "Texture".into() } else { s }
}

/// The files an export would write, in order.
pub fn planned_files(preset: Preset, folder: &Path, name: &str) -> Vec<PathBuf> {
    let name = sanitize_name(name);
    preset.maps().iter().map(|m| folder.join(format!("{}.png", preset.file_stem(&name, m.suffix)))).collect()
}

/// Encodes and writes every map of a preset (in parallel, one thread per map).
pub fn write_maps(maps: &CompositeMaps, preset: Preset, folder: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Could not create {}: {e}", folder.display()))?;
    let files = planned_files(preset, folder, name);
    let results: Vec<Result<(), String>> = std::thread::scope(|s| {
        let handles: Vec<_> = preset
            .maps()
            .iter()
            .zip(&files)
            .map(|(spec, path)| s.spawn(move || write_png(&build_map(maps, spec.kind), path)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("export thread panicked".into()))).collect()
    });
    results.into_iter().collect::<Result<(), String>>()?;
    Ok(files)
}

/// Writes a PNG next to its destination first, then renames it into place.
fn write_png(img: &DynamicImage, path: &Path) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let tmp = path.with_extension("png.tmp");
    let fail = |e: &dyn std::fmt::Display| format!("Could not write {}: {e}", path.display());
    let write = || -> Result<(), String> {
        let file = std::fs::File::create(&tmp).map_err(|e| fail(&e))?;
        let enc = PngEncoder::new_with_quality(std::io::BufWriter::new(file), CompressionType::Fast, FilterType::Adaptive);
        img.write_with_encoder(enc).map_err(|e| fail(&e))?;
        std::fs::rename(&tmp, path).map_err(|e| fail(&e))
    };
    let r = write();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Export settings remembered between runs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportPrefs {
    pub preset: Preset,
    pub folder: Option<PathBuf>,
    /// 0 = full texture-set size, 1 = half, 2 = quarter.
    pub level: u32,
}

type ExportResult = Result<Vec<PathBuf>, String>;

/// The Export Textures window and the background writer.
pub struct Exporter {
    pub prefs: ExportPrefs,
    pub open: bool,
    /// File name prefix; empty = the project name.
    name: String,
    tx: Sender<ExportResult>,
    rx: Receiver<ExportResult>,
    ctx: egui::Context,
    pub busy: bool,
    last: Option<ExportResult>,
}

impl Exporter {
    pub fn new(ctx: egui::Context, prefs: ExportPrefs) -> Self {
        let (tx, rx) = channel();
        Self { prefs, open: false, name: String::new(), tx, rx, ctx, busy: false, last: None }
    }

    fn start(&mut self, maps: CompositeMaps, preset: Preset, folder: PathBuf, name: String) {
        self.busy = true;
        self.last = None;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::Builder::new()
            .name("umber-export".into())
            .spawn(move || {
                let _ = tx.send(write_maps(&maps, preset, &folder, &name));
                ctx.request_repaint();
            })
            .expect("spawn export thread");
    }

    fn poll(&mut self) -> Option<ExportResult> {
        let r = self.rx.try_iter().last()?;
        self.busy = false;
        self.last = Some(r.clone());
        Some(r)
    }
}

/// What still stands in the way of exporting, if anything.
fn blocker(app: &Umber) -> Option<&'static str> {
    if app.meshes.loading.is_some() {
        Some("Waiting for the mesh to load…")
    } else if !app.view.composited() {
        Some("This mesh has no UVs, so there is no texture set to export.")
    } else if app.view.loading_sets() {
        Some("Waiting for materials to load…")
    } else {
        None
    }
}

impl Umber {
    fn export_name(&self) -> String {
        if self.exporter.name.trim().is_empty() { sanitize_name(&self.project.name) } else { sanitize_name(&self.exporter.name) }
    }

    /// Reads the composited maps and starts writing them. Returns false if
    /// export isn't possible right now (the reason goes to the status bar).
    pub fn export_textures(&mut self, folder: PathBuf, frame: &eframe::Frame) -> bool {
        if self.exporter.busy {
            return false;
        }
        if let Some(why) = blocker(self) {
            self.ui_state.status = why.into();
            return false;
        }
        let Some(rs) = frame.wgpu_render_state() else { return false };
        let maps = match self.view.compositor.read_output(&rs.device, &rs.queue, self.exporter.prefs.level) {
            Ok(m) => m,
            Err(e) => {
                self.ui_state.status = format!("Export failed: {e}");
                return false;
            }
        };
        let (preset, name) = (self.exporter.prefs.preset, self.export_name());
        self.ui_state.status = format!("Exporting {} maps ({}²)…", preset.maps().len(), maps.size);
        self.exporter.prefs.folder = Some(folder.clone());
        self.exporter.start(maps, preset, folder, name);
        true
    }

    /// `--export`: exports once everything has loaded and stayed loaded for a
    /// few frames (so a just-applied material has been composited).
    pub fn run_pending_export(&mut self, frame: &eframe::Frame) {
        let Some((folder, frames)) = self.pending_export.take() else { return };
        let settled = blocker(self).is_none()
            && !self.library.scanning()
            && self.pending_apply.is_none()
            && self.pending_doc.is_none()
            && !self.exporter.busy;
        let frames = if settled { frames + 1 } else { 0 };
        if frames < 5 || !self.export_textures(folder.clone(), frame) {
            self.pending_export = Some((folder, frames));
            self.exporter.ctx.request_repaint();
        }
    }

    pub fn process_export_events(&mut self) {
        if let Some(r) = self.exporter.poll() {
            self.ui_state.status = match r {
                Ok(files) => format!(
                    "Exported {} maps to {}",
                    files.len(),
                    files.first().and_then(|f| f.parent()).map(|p| p.display().to_string()).unwrap_or_default()
                ),
                Err(e) => format!("Export failed: {e}"),
            };
        }
    }

    pub fn export_window(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.exporter.open {
            return;
        }
        let mut open = true;
        let mut go: Option<PathBuf> = None;
        let size = self.view.compositor.size();
        let default_name = sanitize_name(&self.project.name);
        let blocked = blocker(self);
        egui::Window::new("Export Textures")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                let ex = &mut self.exporter;
                egui::Grid::new("export_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label("Target");
                    egui::ComboBox::from_id_salt("export_preset")
                        .selected_text(ex.prefs.preset.label())
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for p in Preset::ALL {
                                ui.selectable_value(&mut ex.prefs.preset, p, p.label());
                            }
                        });
                    ui.end_row();

                    ui.label("Size");
                    ex.prefs.level = ex.prefs.level.min(2);
                    egui::ComboBox::from_id_salt("export_size")
                        .selected_text(format!("{} × {}", size >> ex.prefs.level, size >> ex.prefs.level))
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for l in 0..=2 {
                                let s = size >> l;
                                ui.selectable_value(&mut ex.prefs.level, l, format!("{s} × {s}"));
                            }
                        });
                    ui.end_row();

                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut ex.name).hint_text(&default_name).desired_width(240.0));
                    ui.end_row();

                    ui.label("Folder");
                    ui.horizontal(|ui| {
                        let shown = ex.prefs.folder.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Not chosen".into());
                        ui.add_sized([170.0, 20.0], egui::Label::new(RichText::new(shown).color(theme::MUTED)).truncate())
                            .on_hover_text("The maps are written into this folder");
                        if ui.button("Browse…").clicked() {
                            let mut d = rfd::FileDialog::new().set_title("Export textures to");
                            if let Some(f) = &ex.prefs.folder {
                                d = d.set_directory(f);
                            }
                            if let Some(f) = d.pick_folder() {
                                ex.prefs.folder = Some(f);
                            }
                        }
                    });
                    ui.end_row();
                });

                ui.add_space(6.0);
                let name = if ex.name.trim().is_empty() { default_name.clone() } else { sanitize_name(&ex.name) };
                let preset = ex.prefs.preset;
                ui.label(RichText::new("FILES").small().color(theme::MUTED));
                for (spec, f) in preset.maps().iter().zip(planned_files(preset, Path::new(""), &name)) {
                    let depth = if spec.kind == MapKind::Height { "  (16-bit)" } else { "" };
                    ui.label(RichText::new(format!("{}{depth}", f.display())).monospace().small());
                }
                ui.add_space(4.0);
                ui.label(RichText::new(preset.note()).small().color(theme::MUTED));
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let ready = blocked.is_none() && !ex.busy;
                    if ui.add_enabled(ready, egui::Button::new("Export")).clicked() {
                        go = ex.prefs.folder.clone().or_else(|| rfd::FileDialog::new().set_title("Export textures to").pick_folder());
                        if let Some(folder) = &go {
                            let existing: Vec<_> = planned_files(preset, folder, &name).into_iter().filter(|p| p.exists()).collect();
                            if !existing.is_empty() {
                                let ok = rfd::MessageDialog::new()
                                    .set_title("Replace files?")
                                    .set_description(format!(
                                        "{} of these files already exist in {}. Replace them?",
                                        existing.len(),
                                        folder.display()
                                    ))
                                    .set_buttons(rfd::MessageButtons::YesNo)
                                    .show();
                                if ok != rfd::MessageDialogResult::Yes {
                                    go = None;
                                }
                            }
                        }
                    }
                    if ex.busy {
                        ui.spinner();
                        ui.label("Exporting…");
                    } else if let Some(why) = blocked {
                        ui.label(RichText::new(why).color(theme::MUTED));
                    } else if let Some(r) = &ex.last {
                        match r {
                            Ok(files) => ui.label(RichText::new(format!("Exported {} maps", files.len())).color(theme::MUTED)),
                            Err(e) => ui.label(RichText::new(e).color(egui::Color32::from_rgb(230, 110, 100))),
                        };
                    }
                });
            });
        self.exporter.open = open;
        if let Some(folder) = go {
            self.export_textures(folder, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use half::f16;

    fn maps() -> CompositeMaps {
        // 2×2: texel 0 has a known value everywhere, the rest are neutral.
        let base = [[0.5, 0.0, 1.0, 0.5], [0.0, 0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.2, 0.2, 0.2, 0.0]];
        CompositeMaps {
            size: 2,
            base: base.iter().flatten().map(|&v| f16::from_f32(v)).collect(),
            orm: [[200, 64, 255, 9], [255, 128, 0, 0], [255, 255, 0, 0], [0, 0, 0, 0]].concat(),
            normal: [[128, 255, 128, 255], [128, 128, 255, 255], [128, 128, 255, 255], [128, 0, 128, 255]].concat(),
        }
    }

    #[test]
    fn srgb_encoding() {
        assert_eq!(linear_to_srgb(0.0), 0);
        assert_eq!(linear_to_srgb(1.0), 255);
        assert_eq!(linear_to_srgb(0.5), 188);
        assert_eq!(linear_to_srgb(0.21586), 128);
    }

    #[test]
    fn base_colour_is_srgb_and_height_is_16_bit() {
        let m = maps();
        let bc = build_map(&m, MapKind::BaseColor).into_rgb8();
        assert_eq!(bc.get_pixel(0, 0).0, [188, 0, 255]);
        let h = build_map(&m, MapKind::Height).into_luma16();
        assert_eq!(h.get_pixel(0, 0).0[0], 49151); // +0.5
        assert_eq!(h.get_pixel(1, 0).0[0], 0); // −1
        assert_eq!(h.get_pixel(0, 1).0[0], 65535); // +1
        assert_eq!(h.get_pixel(1, 1).0[0], 32768); // flat
    }

    #[test]
    fn packing_and_normals() {
        let m = maps();
        let orm = build_map(&m, MapKind::Packed([Chan::Ao, Chan::Roughness, Chan::Metallic, Chan::One])).into_rgb8();
        assert_eq!(orm.get_pixel(0, 0).0, [200, 64, 255]); // mask preview alpha dropped
        let ms = build_map(&m, MapKind::PackedAlpha([Chan::Metallic, Chan::Metallic, Chan::Metallic, Chan::Smoothness])).into_rgba8();
        assert_eq!(ms.get_pixel(0, 0).0, [255, 255, 255, 191]);
        let gl = build_map(&m, MapKind::Normal { directx: false }).into_rgb8();
        let dx = build_map(&m, MapKind::Normal { directx: true }).into_rgb8();
        assert_eq!(gl.get_pixel(1, 0).0, [128, 128, 255]);
        // A normal tilted towards +Y (up in OpenGL) points down in DirectX.
        assert!(gl.get_pixel(0, 0).0[1] > 250 && dx.get_pixel(0, 0).0[1] < 5);
        assert!(gl.get_pixel(1, 1).0[1] < 5 && dx.get_pixel(1, 1).0[1] > 250);
    }

    #[test]
    fn names_and_files() {
        assert_eq!(sanitize_name("  Rusty crate: v2 "), "Rusty_crate__v2");
        assert_eq!(sanitize_name("///"), "Texture");
        let f = planned_files(Preset::Unreal, Path::new("out"), "Crate");
        assert_eq!(f[0], Path::new("out").join("T_Crate_BC.png"));
        assert_eq!(f.len(), 4);
        let g = planned_files(Preset::Gltf, Path::new("out"), "Crate");
        assert_eq!(g[2], Path::new("out").join("Crate_occlusionRoughnessMetallic.png"));
        for p in Preset::ALL {
            let names = planned_files(p, Path::new(""), "x");
            let unique: std::collections::HashSet<_> = names.iter().collect();
            assert_eq!(unique.len(), names.len(), "{p:?}");
        }
    }

    #[test]
    fn writes_pngs_that_read_back() {
        let dir = std::env::temp_dir().join(format!("umber_export_test_{}", std::process::id()));
        let files = write_maps(&maps(), Preset::Unity, &dir, "T").unwrap();
        assert_eq!(files.len(), 5);
        for f in &files {
            assert!(f.exists(), "{}", f.display());
            assert!(!f.with_extension("png.tmp").exists());
        }
        let h = image::open(dir.join("T_Height.png")).unwrap();
        assert!(matches!(h, DynamicImage::ImageLuma16(_)));
        let ms = image::open(dir.join("T_MetallicSmoothness.png")).unwrap().into_rgba8();
        assert_eq!(ms.get_pixel(0, 0).0, [255, 255, 255, 191]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
