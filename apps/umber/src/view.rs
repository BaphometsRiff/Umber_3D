//! The 3D viewport: layer compositing, drawing, camera, and the paint brush.

use std::collections::HashSet;

use eframe::egui;
use egui::{Color32, Frame, Margin, RichText, Sense, vec2};
use glam::{Vec2, Vec3};
use umber_core::{Composite, LayerId, MaskOp, MaskSource};
use umber_render::{
    Brush, Compositor, EnvironmentSettings, MaterialTextures, MeshData, OrbitCamera, PreviewMaterial, TextureImage, ViewMode,
    Viewport, wgpu,
};
use umber_ui::{Tool, theme};

use crate::mesh::MeshInfo;
use crate::{PREVIEW_TEXTURE_SIZE, Umber};

/// The preview sphere's UVs span 360° × 180°, so U tiles twice as often as V
/// (and 4 × 2 repeats at tiling 1 keeps texels a sensible size).
const SPHERE_UV_BASE: [f32; 2] = [4.0, 2.0];

pub struct ViewportState {
    pub renderer: Viewport,
    pub texture_id: egui::TextureId,
    pub camera: OrbitCamera,
    pub mode: ViewMode,
    pub compositor: Compositor,
    /// The displayed mesh (fitted to radius 1), kept for brush picking.
    mesh_data: MeshData,
    /// `None` while showing the built-in preview sphere.
    pub mesh: Option<MeshInfo>,
    /// Texture sets requested from the library, and ones that failed to load.
    requested: HashSet<String>,
    failed: HashSet<String>,
    /// The compositor output must be bound again (e.g. after the fallback).
    rebind: bool,
    /// Meshes without UVs can't be composited per texel: they show one
    /// texture set with the other layers folded in as constants.
    fallback_set: Option<String>,
    fallback_loaded: Option<String>,
    stroke: Option<Stroke>,
    loading_sets: bool,
    /// Lighting settings and the HDR file in use (`None` = studio lights).
    pub env: EnvironmentSettings,
    pub env_path: Option<std::path::PathBuf>,
}

struct Stroke {
    layer: LayerId,
    erase: bool,
    /// Where the last dab went, in mesh space.
    last: Option<Vec3>,
}

impl ViewportState {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        renderer: Viewport,
        texture_id: egui::TextureId,
        texture_size: u32,
    ) -> Self {
        let mesh_data = MeshData::uv_sphere(128, 64);
        let mut compositor = Compositor::new(device, queue, texture_size);
        compositor.set_mesh(device, queue, &mesh_data, SPHERE_UV_BASE);
        Self {
            renderer,
            texture_id,
            camera: OrbitCamera::default(),
            mode: ViewMode::Lit,
            compositor,
            mesh_data,
            mesh: None,
            requested: HashSet::new(),
            failed: HashSet::new(),
            rebind: true,
            fallback_set: None,
            fallback_loaded: None,
            stroke: None,
            loading_sets: false,
            env: EnvironmentSettings::default(),
            env_path: None,
        }
    }

    /// Layers, masks and painting need UVs; without them we fall back.
    pub fn composited(&self) -> bool {
        self.compositor.has_mesh()
    }

    /// Texture sets used by visible layers are still loading.
    pub fn loading_sets(&self) -> bool {
        self.loading_sets
    }

    /// Shows a mesh (already fitted). `info` is `None` for the preview sphere.
    pub fn set_mesh(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: MeshData, info: Option<MeshInfo>) {
        self.renderer.set_mesh(device, &mesh);
        if info.as_ref().is_none_or(|i| i.has_uvs) {
            let base = if info.is_none() { SPHERE_UV_BASE } else { [1.0, 1.0] };
            self.compositor.set_mesh(device, queue, &mesh, base);
            self.rebind = true;
        } else {
            self.compositor.clear_mesh();
            self.renderer.set_textures(device, queue, None);
            self.fallback_set = None;
            self.fallback_loaded = None;
        }
        self.mesh_data = mesh;
        self.mesh = info;
        self.camera = OrbitCamera::default();
        self.stroke = None;
    }

    /// A texture set finished loading. Returns an error message on failure.
    pub fn texture_loaded(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: String,
        maps: Result<umber_assets::PreviewMaps, String>,
    ) -> Option<String> {
        match maps {
            Ok(maps) => {
                let t = to_gpu(maps);
                self.compositor.set_texture_set(device, queue, &id, &t);
                if self.fallback_set.as_deref() == Some(id.as_str()) {
                    self.renderer.set_textures(device, queue, Some(&t));
                    self.fallback_loaded = Some(id);
                }
                None
            }
            Err(e) => {
                if self.fallback_set.as_deref() == Some(id.as_str()) {
                    self.fallback_loaded = Some(id.clone());
                }
                self.failed.insert(id);
                Some(format!("Could not load textures: {e}"))
            }
        }
    }

    pub fn end_stroke(&mut self) {
        self.stroke = None;
    }

    pub fn undo_stroke(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        self.stroke = None;
        self.compositor.undo_stroke(device, queue).is_some()
    }
}

impl Umber {
    /// Composites the stack (or prepares the fallback) and renders the viewport.
    fn update_viewport_textures(&mut self, frame: &eframe::Frame) -> Option<PreviewMaterial> {
        let rs = frame.wgpu_render_state()?;
        let v = &mut self.view;
        if v.composited() {
            let status = v.compositor.update(&rs.device, &rs.queue, &self.project);
            for id in &status.missing_sets {
                if !v.requested.contains(id) && !v.failed.contains(id) && self.library.request_preview(id, PREVIEW_TEXTURE_SIZE) {
                    v.requested.insert(id.clone());
                }
            }
            v.loading_sets = status.missing_sets.iter().any(|id| !v.failed.contains(id));
            if status.recomposited || v.rebind {
                let [b, o, n] = v.compositor.output();
                v.renderer.set_texture_views(&rs.device, b, o, n);
                v.rebind = false;
            }
            Some(PreviewMaterial::composited())
        } else {
            let comp = self.project.composite();
            if comp.texture_set != v.fallback_set {
                v.fallback_set = comp.texture_set.clone();
                v.fallback_loaded = None;
                match &comp.texture_set {
                    Some(id) => {
                        self.library.request_preview(id, PREVIEW_TEXTURE_SIZE);
                    }
                    None => v.renderer.set_textures(&rs.device, &rs.queue, None),
                }
            }
            v.loading_sets = comp.texture_set.is_some() && v.fallback_loaded != comp.texture_set;
            v.rebind = true;
            Some(fallback_material(&comp))
        }
    }

    /// Starts a stroke on the selected layer, giving it a paint mask if needed.
    fn begin_stroke(&mut self, erase: bool, frame: &eframe::Frame) -> bool {
        let Some(rs) = frame.wgpu_render_state() else { return false };
        let Some(layer) = self.project.selected_layer_mut() else {
            self.ui_state.status = "Select a layer to paint on".into();
            return false;
        };
        if !layer.visible {
            self.ui_state.status = format!("\"{}\" is hidden", layer.name);
        }
        if !layer.mask.has_paint() {
            let first = layer.mask.components.is_empty();
            if layer.mask.add(MaskSource::Paint).is_none() {
                self.ui_state.status = "This layer's mask is full; remove a component to paint".into();
                return false;
            }
            // Painting on an unmasked layer starts it hidden (paint reveals);
            // erasing starts it visible (erase cuts away). On an existing mask
            // paint adds coverage and erase removes it.
            if first && erase {
                layer.mask.components[0].op = MaskOp::Add;
            }
            self.ui_state.status = match (first, erase) {
                (true, false) => format!("Added a paint mask to \"{}\": paint reveals it, E erases", layer.name),
                (true, true) => format!("Added a paint mask to \"{}\": erase hides it, B paints it back", layer.name),
                (false, _) => format!("Added a paint mask to \"{}\": B adds coverage, E removes it", layer.name),
            };
        }
        layer.mask.enabled = true;
        let id = layer.id;
        self.view.compositor.begin_stroke(&rs.device, &rs.queue, id);
        self.view.stroke = Some(Stroke { layer: id, erase, last: None });
        true
    }

    /// Continues the stroke to the surface under `pointer`.
    fn stroke_to(&mut self, pointer: egui::Pos2, rect: egui::Rect, frame: &eframe::Frame) {
        let Some(rs) = frame.wgpu_render_state() else { return };
        let v = &mut self.view;
        let Some(stroke) = v.stroke.as_mut() else { return };
        let ndc = Vec2::new(
            (pointer.x - rect.min.x) / rect.width() * 2.0 - 1.0,
            1.0 - (pointer.y - rect.min.y) / rect.height() * 2.0,
        );
        let (origin, dir) = v.camera.ray(ndc, rect.width() / rect.height().max(1.0));
        let Some(hit) = v.mesh_data.raycast(origin, dir) else { return };

        let s = &self.ui_state;
        let radius = s.brush_size * 0.5 * v.camera.pixel_size_at(hit.t, rect.height());
        let spacing = (radius * 2.0 * s.brush_spacing).max(radius * 0.05);
        let mut centers = Vec::new();
        match stroke.last {
            None => {
                centers.push(hit.position);
                stroke.last = Some(hit.position);
            }
            Some(last) => {
                let d = hit.position - last;
                let n = (d.length() / spacing).floor() as usize;
                if n == 0 {
                    return;
                }
                let step = d.normalize() * spacing;
                for k in 1..=n.min(512) {
                    centers.push(last + step * k as f32);
                }
                stroke.last = Some(last + step * n as f32);
            }
        }
        if s.symmetry_x {
            let mirrored: Vec<Vec3> = centers.iter().map(|c| Vec3::new(-c.x, c.y, c.z)).collect();
            centers.extend(mirrored);
        }
        let brush = Brush {
            camera: v.camera.eye().to_array(),
            radius,
            hardness: s.brush_hardness,
            strength: s.brush_strength,
            erase: stroke.erase,
        };
        let pts: Vec<[f32; 3]> = centers.iter().map(|c| c.to_array()).collect();
        v.compositor.paint(&rs.device, &rs.queue, stroke.layer, &pts, &brush);
    }

    pub(crate) fn viewport_panel(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let rect = ui.max_rect();
        let ppp = ui.ctx().pixels_per_point();
        let px = ((rect.width() * ppp).round().max(1.0) as u32, (rect.height() * ppp).round().max(1.0) as u32);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());

        // Input: brush on the left button with Paint/Erase (Alt orbits),
        // otherwise left-drag orbits. Right/middle pan, scroll zooms.
        let tool = self.ui_state.tool;
        let brush_tool = matches!(tool, Tool::Paint | Tool::Erase);
        let (alt, primary_pressed, primary_down, pointer) =
            ui.input(|i| (i.modifiers.alt, i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.hover_pos()));
        let painting = brush_tool && !alt;
        if painting && primary_pressed && resp.hovered() {
            if !self.view.composited() {
                self.ui_state.status = "Painting needs a mesh with UVs".into();
            } else if self.begin_stroke(tool == Tool::Erase, frame) {
                if let Some(p) = pointer {
                    self.stroke_to(p, rect, frame);
                }
            }
        } else if self.view.stroke.is_some() {
            if primary_down {
                if let Some(p) = pointer {
                    self.stroke_to(p, rect, frame);
                }
            } else {
                self.view.stroke = None;
            }
        }
        let d = resp.drag_delta();
        let shift = ui.input(|i| i.modifiers.shift);
        if resp.dragged_by(egui::PointerButton::Primary) && (!painting || alt) && self.view.stroke.is_none() {
            self.view.camera.orbit(d.x, d.y);
        } else if resp.dragged_by(egui::PointerButton::Secondary) && shift && self.view.renderer.has_environment() {
            // Shift + right-drag turns the environment (the light moves with it).
            self.view.env.rotation = crate::environment::wrap_degrees(self.view.env.rotation + d.x * 0.4);
        } else if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
            self.view.camera.pan(d.x, d.y);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.view.camera.zoom(scroll);
            }
        }
        if resp.double_clicked() && !painting {
            self.view.camera = OrbitCamera::default();
        }

        let material = self.update_viewport_textures(frame);
        if let (Some(rs), Some(mat)) = (frame.wgpu_render_state(), material) {
            if self.view.renderer.resize(&rs.device, px.0, px.1) {
                rs.renderer.write().update_egui_texture_from_wgpu_texture(
                    &rs.device,
                    self.view.renderer.color_view(),
                    wgpu::FilterMode::Linear,
                    self.view.texture_id,
                );
            }
            self.view.renderer.render(&rs.device, &rs.queue, &self.view.camera, &mat, self.view.mode, &self.view.env);
        }
        ui.painter().image(
            self.view.texture_id,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        // Brush cursor.
        if brush_tool && resp.hovered() {
            if let Some(p) = pointer {
                let r = self.ui_state.brush_size * 0.5;
                let col = if tool == Tool::Erase { Color32::from_rgb(255, 140, 140) } else { Color32::WHITE };
                ui.painter().circle_stroke(p, r + 1.0, egui::Stroke::new(1.0, Color32::from_black_alpha(160)));
                ui.painter().circle_stroke(p, r, egui::Stroke::new(1.0, col));
                ui.painter().circle_stroke(p, r * self.ui_state.brush_hardness.max(0.05), egui::Stroke::new(1.0, col.gamma_multiply(0.35)));
                ui.ctx().set_cursor_icon(egui::CursorIcon::None);
            }
        }

        self.viewport_overlays(ui, rect, frame);
    }

    fn viewport_overlays(&mut self, ui: &mut egui::Ui, rect: egui::Rect, frame: &eframe::Frame) {
        let overlay = Frame::new().fill(Color32::from_rgba_unmultiplied(26, 28, 32, 230)).corner_radius(5).inner_margin(Margin::same(3));
        egui::Area::new(egui::Id::unique("channel_switcher")).fixed_pos(rect.left_top() + vec2(12.0, 12.0)).show(ui.ctx(), |ui| {
            overlay.show(ui, |ui| {
                ui.horizontal(|ui| {
                    for mode in ViewMode::ALL {
                        let r = ui.selectable_value(&mut self.view.mode, mode, mode.label());
                        if mode == ViewMode::Mask {
                            r.on_hover_text("The selected layer's mask (white = visible)");
                        }
                    }
                });
            });
        });

        let mut want_sphere = false;
        let mut want_open = false;
        egui::Area::new(egui::Id::unique("mesh_switcher"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(rect.right_top() + vec2(-12.0, 12.0))
            .show(ui.ctx(), |ui| {
                overlay.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(self.view.mesh.is_none(), "Sphere").clicked() && self.view.mesh.is_some() {
                            want_sphere = true;
                        }
                        if let Some(info) = &self.view.mesh {
                            let _ = ui.selectable_label(true, &info.name).on_hover_text(format!(
                                "{}\n{} vertices{}",
                                info.summary(),
                                info.vertices,
                                if info.notes.is_empty() { String::new() } else { format!("\n{}", info.notes.join("\n")) }
                            ));
                        }
                        ui.separator();
                        if ui.button("Open Mesh…").on_hover_text("glTF, GLB, FBX, OBJ, or a .zip containing one").clicked() {
                            want_open = true;
                        }
                    });
                });
            });
        // Lighting gets its own row so the top bars don't collide on narrow viewports.
        egui::Area::new(egui::Id::unique("lighting"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(rect.right_top() + vec2(-12.0, 52.0))
            .show(ui.ctx(), |ui| {
                overlay.show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    self.environment_menu(ui, frame);
                });
            });
        if want_sphere {
            self.use_sphere(frame);
        }
        if want_open {
            self.open_mesh_dialog();
        }

        let busy = if self.meshes.loading.is_some() {
            Some("Loading mesh…")
        } else if self.env_loader.loading.is_some() {
            Some("Loading environment…")
        } else if self.view.loading_sets {
            Some("Loading textures…")
        } else {
            None
        };
        if let Some(text) = busy {
            egui::Area::new(egui::Id::unique("viewport_loading")).fixed_pos(rect.center_bottom() - vec2(80.0, 56.0)).show(ui.ctx(), |ui| {
                overlay.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0));
                        ui.label(RichText::new(text).color(theme::DIM));
                    });
                });
            });
        }
        if let Some(info) = self.view.mesh.as_ref().filter(|m| !m.has_uvs) {
            egui::Area::new(egui::Id::unique("no_uv_warning")).fixed_pos(rect.left_top() + vec2(12.0, 52.0)).show(ui.ctx(), |ui| {
                overlay.show(ui, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} has no UVs: simplified triplanar preview. Masks and painting need UVs.",
                            info.name
                        ))
                        .color(Color32::from_rgb(0xF5, 0xB0, 0x4A)),
                    );
                });
            });
        }

        let what = if self.view.mesh.is_some() { "Mesh" } else { "Preview sphere" };
        let hint = match self.ui_state.tool {
            Tool::Paint | Tool::Erase => {
                "drag: paint  •  Alt+drag: orbit  •  right-drag: pan  •  [ ]: brush size  •  Ctrl+Z: undo stroke"
            }
            _ => "drag: orbit  •  right-drag: pan  •  scroll: zoom  •  double-click: reset  •  B: paint  •  E: erase",
        };
        ui.painter().text(
            rect.right_bottom() - vec2(14.0, 12.0),
            egui::Align2::RIGHT_BOTTOM,
            format!("{what}  •  {hint}"),
            egui::FontId::proportional(11.0),
            theme::MUTED,
        );
    }
}

/// The single-texture preview for meshes without UVs (always triplanar).
fn fallback_material(c: &Composite) -> PreviewMaterial {
    PreviewMaterial {
        base_m: c.base_color.map(|a| a.m),
        base_c: c.base_color.map(|a| a.c),
        orm_m: [c.ambient_occlusion.m, c.roughness.m, c.metallic.m],
        orm_c: [c.ambient_occlusion.c, c.roughness.c, c.metallic.c],
        height: c.height.c,
        normal_strength: c.normal_strength,
        uv_scale: [c.uv_scale; 2],
        triplanar: true,
        composited: false,
    }
}

fn to_gpu(maps: umber_assets::PreviewMaps) -> MaterialTextures {
    let img = |i: image::RgbaImage| TextureImage { width: i.width(), height: i.height(), rgba: i.into_raw() };
    let neutral = MaterialTextures::neutral();
    MaterialTextures {
        // A set without a colour map shows mid grey rather than white.
        base: maps.base.map(img).unwrap_or(TextureImage::solid([188, 188, 188, 255])),
        orm: img(maps.orm),
        normal: maps.normal.map(img).unwrap_or(neutral.normal),
    }
}
