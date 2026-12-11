//! Viewport lighting: choosing an HDR environment (or the built-in studio
//! lights), loading it in the background, and its settings.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use egui::RichText;
use serde::{Deserialize, Serialize};
use umber_render::{EnvironmentData, EnvironmentSettings};
use umber_ui::theme;

use crate::Umber;

/// Width environments are resized to (2048 × 1024; the specular map's top
/// level is half that).
const ENV_WIDTH: u32 = 2048;
pub const STORAGE_ENV: &str = "environment";

type EnvResult = (PathBuf, Result<EnvironmentData, String>);

pub struct EnvLoader {
    ctx: egui::Context,
    tx: Sender<EnvResult>,
    rx: Receiver<EnvResult>,
    pub loading: Option<PathBuf>,
}

impl EnvLoader {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self { ctx, tx, rx, loading: None }
    }

    pub fn load(&mut self, path: PathBuf) {
        self.loading = Some(path.clone());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::Builder::new()
            .name("umber-env".into())
            .spawn(move || {
                let r = umber_assets::load_equirect(&path, ENV_WIDTH)
                    .map(|img| EnvironmentData::from_equirect(img.width, img.height, &img.rgb));
                let _ = tx.send((path, r));
                ctx.request_repaint();
            })
            .expect("spawn environment thread");
    }

    /// The finished load for the most recent request, if any.
    fn poll(&mut self) -> Option<EnvResult> {
        let mut latest = None;
        for r in self.rx.try_iter() {
            if self.loading.as_deref() == Some(r.0.as_path()) {
                latest = Some(r);
            }
        }
        if latest.is_some() {
            self.loading = None;
        }
        latest
    }
}

/// Lighting choices remembered between runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvPrefs {
    /// `None` = studio lights.
    pub path: Option<PathBuf>,
    pub rotation: f32,
    pub exposure: f32,
    pub background: bool,
    pub blur: f32,
}

impl Default for EnvPrefs {
    fn default() -> Self {
        let s = EnvironmentSettings::default();
        Self { path: None, rotation: s.rotation, exposure: s.exposure, background: s.background, blur: s.blur }
    }
}

impl EnvPrefs {
    pub fn settings(&self) -> EnvironmentSettings {
        EnvironmentSettings { rotation: self.rotation, exposure: self.exposure, background: self.background, blur: self.blur }
    }

    pub fn store(&mut self, s: &EnvironmentSettings, path: Option<&Path>) {
        self.rotation = s.rotation;
        self.exposure = s.exposure;
        self.background = s.background;
        self.blur = s.blur;
        self.path = path.map(Path::to_path_buf);
    }
}

pub fn display_name(path: &Path) -> String {
    umber_assets::EnvironmentFile::new(path.to_path_buf()).display_name
}

/// Keeps a rotation in -180..180 degrees.
pub fn wrap_degrees(d: f32) -> f32 {
    (d + 180.0).rem_euclid(360.0) - 180.0
}

impl Umber {
    /// Switches lighting: an HDR file (loaded in the background) or `None`
    /// for the studio lights.
    pub fn choose_environment(&mut self, path: Option<PathBuf>, frame: &eframe::Frame) {
        match path {
            Some(p) => {
                self.ui_state.status = format!("Loading environment {}…", display_name(&p));
                self.env_loader.load(p);
            }
            None => {
                self.env_loader.loading = None;
                if let Some(rs) = frame.wgpu_render_state() {
                    self.view.renderer.set_environment(&rs.device, &rs.queue, None);
                }
                self.view.env_path = None;
                self.ui_state.status = "Lighting: studio lights".into();
            }
        }
    }

    pub fn process_env_events(&mut self, frame: &eframe::Frame) {
        if let Some(q) = self.pending_env.take() {
            match self.library.environments().into_iter().find(|e| e.display_name.to_lowercase().contains(&q.to_lowercase())) {
                Some(e) => {
                    let p = e.path.clone();
                    self.choose_environment(Some(p), frame);
                }
                None if self.library.scanning() => self.pending_env = Some(q),
                None => self.ui_state.status = format!("No environment matches \"{q}\""),
            }
        }
        let Some((path, result)) = self.env_loader.poll() else { return };
        match result {
            Ok(data) => {
                if let Some(rs) = frame.wgpu_render_state() {
                    self.view.renderer.set_environment(&rs.device, &rs.queue, Some(&data));
                }
                self.ui_state.status = format!("Lighting: {}", display_name(&path));
                self.view.env_path = Some(path);
            }
            Err(e) => self.ui_state.status = format!("Could not load environment {}: {e}", path.display()),
        }
    }

    /// The lighting menu in the viewport's top-right overlay.
    pub fn environment_menu(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let current = match &self.view.env_path {
            Some(p) => display_name(p),
            None => "Studio lights".into(),
        };
        let mut choose: Option<Option<PathBuf>> = None;
        ui.menu_button(format!("Lighting: {current}"), |ui| {
            ui.set_min_width(260.0);
            ui.label(RichText::new("ENVIRONMENT").small().color(theme::MUTED));
            if ui.selectable_label(self.view.env_path.is_none(), "Studio lights").clicked() {
                choose = Some(None);
            }
            let envs = self.library.environments();
            for e in &envs {
                let on = self.view.env_path.as_deref() == Some(e.path.as_path());
                if ui.selectable_label(on, &e.display_name).on_hover_text(e.path.display().to_string()).clicked() {
                    choose = Some(Some(e.path.clone()));
                }
            }
            if envs.is_empty() {
                ui.label(
                    RichText::new("HDRIs (.hdr) in library folders show up here.").small().color(theme::MUTED),
                );
            }
            if ui.button("Open HDRI…").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("Open HDR environment")
                    .add_filter("HDR environment", &["hdr", "exr"])
                    .pick_file()
                {
                    choose = Some(Some(p));
                }
            }

            ui.separator();
            let has_env = self.view.renderer.has_environment();
            let s = &mut self.view.env;
            ui.add_enabled_ui(has_env, |ui| {
                egui::Grid::new("env_settings").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Rotation");
                    ui.add(egui::Slider::new(&mut s.rotation, -180.0..=180.0).suffix("°").max_decimals(0));
                    ui.end_row();
                    ui.label("Exposure");
                    ui.add(egui::Slider::new(&mut s.exposure, -4.0..=4.0).suffix(" EV").max_decimals(1));
                    ui.end_row();
                    ui.label("Background");
                    ui.checkbox(&mut s.background, "Show");
                    ui.end_row();
                    ui.label("Blur");
                    ui.add_enabled(s.background, egui::Slider::new(&mut s.blur, 0.0..=1.0).max_decimals(2));
                    ui.end_row();
                });
                ui.label(RichText::new("Shift + right-drag in the viewport rotates it").small().color(theme::MUTED));
            });
        });
        if let Some(c) = choose {
            ui.close();
            self.choose_environment(c, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_wraps() {
        assert_eq!(wrap_degrees(190.0), -170.0);
        assert_eq!(wrap_degrees(-190.0), 170.0);
        assert_eq!(wrap_degrees(45.0), 45.0);
    }

    #[test]
    fn prefs_round_trip_settings() {
        let mut p = EnvPrefs::default();
        let s = EnvironmentSettings { rotation: 30.0, exposure: -1.5, background: false, blur: 0.8 };
        p.store(&s, Some(Path::new("D:/hdri/sky.hdr")));
        assert_eq!(p.settings(), s);
        let back: EnvPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.path.as_deref(), Some(Path::new("D:/hdri/sky.hdr")));
        // Missing fields (older saves) fall back to defaults.
        let old: EnvPrefs = serde_json::from_str(r#"{"rotation": 10.0}"#).unwrap();
        assert!(old.path.is_none() && old.background);
    }
}
