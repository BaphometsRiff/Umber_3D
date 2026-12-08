use egui::{Align, Color32, Layout, RichText, Sense, Stroke, Ui, vec2};
use umber_assets::{Category, LibrarySource, MaterialEntry, starter_materials};
use umber_core::{BlendMode, Channel, Layer, LayerKind, Mask, MaskOp, MaskSource, MaterialParams, Project, Projection};

use crate::theme::*;
use crate::widgets::*;
use crate::{ImportedItem, ImportedLibrary, LibraryAction, PropertyTab, Tool, UiState};

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

// --- toolbar -----------------------------------------------------------------

/// Returns `true` when "Export Textures" was clicked.
pub fn toolbar(ui: &mut Ui, state: &mut UiState) -> bool {
    let mut export = false;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for t in Tool::ALL {
            if tool_button(ui, t.key(), state.tool == t)
                .on_hover_text(format!("{} ({})", t.label(), t.key()))
                .clicked()
            {
                state.tool = t;
            }
        }
        ui.add_space(8.0);
        ui.separator();
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.spacing_mut().slider_width = 100.0;
        ui.label(RichText::new("Size").color(DIM));
        ui.add(egui::Slider::new(&mut state.brush_size, 1.0..=512.0).logarithmic(true).suffix(" px").max_decimals(0));
        ui.label(RichText::new("Strength").color(DIM));
        ui.add(egui::Slider::new(&mut state.brush_strength, 0.0..=1.0).fixed_decimals(2));
        ui.label(RichText::new("Hardness").color(DIM));
        ui.add(egui::Slider::new(&mut state.brush_hardness, 0.0..=1.0).fixed_decimals(2));
        ui.label(RichText::new("Spacing").color(DIM));
        ui.add(egui::Slider::new(&mut state.brush_spacing, 0.01..=1.0).fixed_decimals(2));
        ui.separator();
        ui.toggle_value(&mut state.symmetry_x, "Symmetry X");

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(4.0);
            if primary_button(ui, "Export Textures").clicked() {
                export = true;
            }
            if ui.button("Bake Mesh Maps").clicked() {
                state.status = "Mesh maps (position, normal, curvature) are baked automatically when a mesh loads".into();
            }
        });
    });
    export
}

/// --- library -----------------------------------------------------------------

/// Returns what the user asked the library to do this frame, if anything.
pub fn library_panel(ui: &mut Ui, state: &mut UiState, imported: &ImportedLibrary) -> Option<LibraryAction> {
    let mut action = None;
    section_header(ui, "LIBRARY");
    let sources = LibrarySource::ALL.map(|s| s.label());
    let cur = LibrarySource::ALL.iter().position(|s| *s == state.library_source).unwrap_or(0);
    if let Some(i) = segmented(ui, &sources, cur) {
        state.library_source = LibrarySource::ALL[i];
    }
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut state.library_search)
            .hint_text(format!("Search {} materials…", state.library_source.label()))
            .desired_width(f32::INFINITY),
    );
    ui.add_space(2.0);
    let q = state.library_search.to_lowercase();

    match state.library_source {
        LibrarySource::Local => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if chip(ui, "All", state.library_filter.is_none()).clicked() {
                    state.library_filter = None;
                }
                for c in Category::ALL {
                    if chip(ui, c.label(), state.library_filter == Some(c)).clicked() {
                        state.library_filter = Some(c);
                    }
                }
            });
            ui.add_space(6.0);
            let mats = starter_materials();
            let items: Vec<(usize, &MaterialEntry)> = mats
                .iter()
                .enumerate()
                .filter(|(_, m)| state.library_filter.is_none_or(|c| c == m.category))
                .filter(|(_, m)| q.is_empty() || m.name.to_lowercase().contains(&q))
                .collect();
            material_grid(ui, items.len(), |ui, n, cell| {
                let (i, m) = items[n];
                let sel = state.library_selected == Some(i);
                let r = swatch(ui, rgb(m.swatch.0), rgb(m.swatch.1), sel, cell)
                    .on_hover_text("Click to select, double-click to add as a fill layer");
                if r.clicked() {
                    state.library_selected = Some(i);
                }
                if r.double_clicked() {
                    action = Some(LibraryAction::ApplyBuiltin(m.clone()));
                }
                (m.name.to_owned(), sel)
            });
        }
        LibrarySource::Imported => {
            ui.add_space(4.0);
            let items: Vec<&ImportedItem> =
                imported.items.iter().filter(|it| q.is_empty() || it.name.to_lowercase().contains(&q)).collect();
            if imported.folders.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No folders imported yet.").color(DIM));
                    ui.label(
                        RichText::new("Add a folder of texture sets or .zip downloads (Poly Haven, ambientCG…).")
                            .small()
                            .color(MUTED),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    let n = imported.items.len();
                    ui.label(RichText::new(format!("{n} material{}", if n == 1 { "" } else { "s" })).small().color(MUTED));
                    if imported.scanning {
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(RichText::new("Scanning…").small().color(MUTED));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Rescan").clicked() {
                            action = Some(LibraryAction::Rescan);
                        }
                    });
                });
                ui.add_space(4.0);
                material_grid(ui, items.len(), |ui, n, cell| {
                    let it = items[n];
                    let sel = state.library_selected_imported.as_deref() == Some(it.id);
                    let r = image_tile(ui, it.thumb, sel, cell).on_hover_ui(|ui| {
                        ui.label(RichText::new(it.name).strong());
                        ui.label(RichText::new(&it.detail).small().color(DIM));
                        ui.label(RichText::new("Double-click to add as a fill layer").small().color(MUTED));
                    });
                    if r.clicked() {
                        state.library_selected_imported = Some(it.id.to_owned());
                    }
                    if r.double_clicked() {
                        action = Some(LibraryAction::ApplyImported(it.id.to_owned()));
                    }
                    (it.name.to_owned(), sel)
                });
            }
        }
        LibrarySource::PolyHaven | LibrarySource::AmbientCg => {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(format!("{} browsing is coming soon.", state.library_source.label())).color(DIM));
                ui.label(
                    RichText::new("Until then, download materials and add their folder under Imported.")
                        .small()
                        .color(MUTED),
                );
            });
        }
    }

    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(4.0);
        if ui
            .add_sized([ui.available_width(), 30.0], egui::Button::new(RichText::new("+  Import Folder…").color(DIM)))
            .clicked()
        {
            state.library_source = LibrarySource::Imported;
            action = Some(LibraryAction::ImportFolder);
        }
        if state.library_source == LibrarySource::Imported && !imported.folders.is_empty() {
            ui.add_space(4.0);
            for (i, f) in imported.folders.iter().enumerate().rev() {
                ui.horizontal(|ui| {
                    if ui.small_button("✕").on_hover_text("Remove from library (files are not deleted)").clicked() {
                        action = Some(LibraryAction::RemoveFolder(i));
                    }
                    ui.add(egui::Label::new(RichText::new(f.display().to_string()).small().color(MUTED)).truncate());
                });
            }
            ui.label(RichText::new("FOLDERS").size(10.0).strong().color(MUTED));
        }
    });
    action
}

/// Scrollable grid of library tiles; `tile` draws one tile and returns its
/// caption and whether it is selected.
fn material_grid(ui: &mut Ui, count: usize, mut tile: impl FnMut(&mut Ui, usize, f32) -> (String, bool)) {
    let reserve = 120.0;
    egui::ScrollArea::vertical()
        .id_salt("library_grid")
        .max_height((ui.available_height() - reserve).max(120.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let gap = 8.0;
            let cols = ((ui.available_width() + gap) / (84.0 + gap)).floor().max(1.0) as usize;
            let cell = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            egui::Grid::new("library_grid_inner").spacing(vec2(gap, 6.0)).show(ui, |ui| {
                for n in 0..count {
                    ui.vertical(|ui| {
                        ui.set_width(cell);
                        let (caption, sel) = tile(ui, n, cell);
                        ui.add(
                            egui::Label::new(RichText::new(caption).size(10.0).color(if sel { TEXT } else { DIM }))
                                .truncate(),
                        );
                    });
                    if (n + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
            if count == 0 {
                ui.label(RichText::new("No materials match.").color(MUTED));
            }
        });
}

// --- layers ------------------------------------------------------------------

/// `thumb` looks up the thumbnail of an imported texture set by id.
pub fn layers_panel(ui: &mut Ui, project: &mut Project, thumb: &dyn Fn(&str) -> Option<egui::TextureId>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("LAYERS").size(11.0).strong().color(DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let can_delete = project.selected.is_some();
            if ui.add_enabled(can_delete, egui::Button::new("Delete").small()).on_hover_text("Delete layer").clicked() {
                if let Some(id) = project.selected {
                    project.remove_layer(id);
                }
            }
            let sel = project.selected;
            if ui.add_enabled(sel.is_some(), egui::Button::new("▼").small()).on_hover_text("Move layer down").clicked() {
                if let Some(id) = sel {
                    project.move_layer(id, -1);
                }
            }
            if ui.add_enabled(sel.is_some(), egui::Button::new("▲").small()).on_hover_text("Move layer up").clicked() {
                if let Some(id) = sel {
                    project.move_layer(id, 1);
                }
            }
            if ui.small_button("+ Paint").on_hover_text("A material you paint on with the brush (B); E erases").clicked() {
                let n = project.layers.len() + 1;
                project.add_layer(format!("Paint {n}"), LayerKind::Paint, MaterialParams::default());
            }
            if ui.small_button("+ Fill").clicked() {
                let n = project.layers.len() + 1;
                project.add_layer(format!("Fill {n}"), LayerKind::Fill, MaterialParams::default());
            }
        });
    });
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, BORDER));
    ui.add_space(6.0);

    egui::ScrollArea::vertical().id_salt("layers").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
        // Top of the stack is drawn first.
        let ids: Vec<_> = project.layers.iter().rev().map(|l| l.id).collect();
        for id in ids {
            let selected = project.selected == Some(id);
            let layer = project.layer_mut(id).expect("layer id from list");
            let row_h = 48.0;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let fill = if selected { BG4 } else if resp.hovered() { BG3 } else { BG2 };
            ui.painter().rect_filled(rect, 5.0, fill);
            if selected {
                ui.painter().rect_stroke(rect, 5.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(8.0, 7.0))).layout(Layout::left_to_right(Align::Center)));
            eye_toggle(&mut child, &mut layer.visible);
            let (t, _) = child.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            match layer.texture_set.as_deref().and_then(thumb) {
                Some(tex) => {
                    child.painter().image(tex, t, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    let c = layer.material.base_color.map(|v| (v.powf(1.0 / 2.2) * 255.0) as u8);
                    child.painter().rect_filled(t, 3.0, if layer.texture_set.is_some() { BG3 } else { rgb(c) });
                }
            }
            if layer.mask.is_active() {
                let (m, _) = child.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
                child.painter().rect_filled(m, 3.0, Color32::from_gray(200));
                child.painter().rect_filled(m.split_left_right_at_fraction(0.5).1, 0.0, Color32::from_gray(30));
            }
            child.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let name_col = if layer.visible { TEXT } else { MUTED };
                ui.label(RichText::new(&layer.name).color(name_col));
                let kind = if layer.texture_set.is_some() { "Texture Fill" } else { layer.kind.label() };
                ui.label(RichText::new(format!("{kind}  ·  {}", layer.blend.label())).size(10.0).color(MUTED));
            });
            child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{:.0}%", layer.opacity * 100.0)).size(11.0).color(DIM));
            });
            if resp.clicked() {
                project.selected = Some(id);
            }
            ui.add_space(2.0);
        }
        if project.layers.is_empty() {
            ui.label(RichText::new("No layers. Add a fill layer or double-click a library material.").color(MUTED));
        }
    });
}

// --- properties --------------------------------------------------------------

/// `texture_info` describes the selected layer's texture set (name and maps),
/// when it has one.
pub fn properties_panel(ui: &mut Ui, project: &mut Project, state: &mut UiState, texture_info: Option<&str>) {
    let Some(layer) = project.selected_layer_mut() else {
        section_header(ui, "PROPERTIES");
        ui.label(RichText::new("Select a layer to edit it.").color(MUTED));
        return;
    };
    section_header(ui, &format!("PROPERTIES  —  {}", layer.name.to_uppercase()));

    egui::Grid::new("layer_props").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
        ui.label(RichText::new("Name").color(DIM));
        ui.add(egui::TextEdit::singleline(&mut layer.name).desired_width(f32::INFINITY));
        ui.end_row();
        ui.label(RichText::new("Blend").color(DIM));
        egui::ComboBox::from_id_salt("blend").selected_text(layer.blend.label()).width(ui.available_width()).show_ui(ui, |ui| {
            for b in BlendMode::ALL {
                ui.selectable_value(&mut layer.blend, b, b.label());
            }
        });
        ui.end_row();
        ui.label(RichText::new("Opacity").color(DIM));
        ui.add(egui::Slider::new(&mut layer.opacity, 0.0..=1.0).fixed_decimals(2));
        ui.end_row();
    });
    ui.add_space(6.0);

    let tabs = [PropertyTab::Material, PropertyTab::Mask, PropertyTab::Adjust];
    let cur = tabs.iter().position(|t| *t == state.property_tab).unwrap_or(0);
    if let Some(i) = segmented(ui, &["Material", "Mask", "Adjust"], cur) {
        state.property_tab = tabs[i];
    }
    ui.add_space(6.0);

    match state.property_tab {
        PropertyTab::Material => {
            let textured = layer.texture_set.is_some();
            if textured {
                egui::Frame::new().fill(BG2).corner_radius(4).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(texture_info.unwrap_or("Texture set not found in the library")).color(DIM));
                    ui.label(RichText::new("Values below multiply the texture maps.").small().color(MUTED));
                });
                ui.add_space(4.0);
                egui::Grid::new("tiling").num_columns(2).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
                    ui.label(RichText::new("Projection").color(DIM));
                    ui.horizontal(|ui| {
                        for p in Projection::ALL {
                            let help = match p {
                                Projection::Uv => "Follow the mesh's UV layout",
                                Projection::Triplanar => "Project along X, Y and Z: no seams or stretching, ignores UVs",
                            };
                            ui.selectable_value(&mut layer.projection, p, p.label()).on_hover_text(help);
                        }
                    });
                    ui.end_row();
                    ui.label(RichText::new("Tiling").color(DIM));
                    ui.add(egui::Slider::new(&mut layer.uv_scale, 0.25..=8.0).logarithmic(true).fixed_decimals(2));
                    ui.end_row();
                });
                ui.add_space(4.0);
            }
            let max = if textured { 2.0 } else { 1.0 };
            let m = &mut layer.material;
            egui::Grid::new("channels").num_columns(2).spacing(vec2(10.0, 10.0)).show(ui, |ui| {
                for ch in Channel::ALL {
                    let mut on = m.is_enabled(ch);
                    ui.checkbox(&mut on, ch.label());
                    m.set_enabled(ch, on);
                    ui.add_enabled_ui(on, |ui| match ch {
                        Channel::BaseColor => {
                            // egui round-trips the colour through HSV every
                            // frame; only store it when the user changes it,
                            // or float drift marks the project modified (and
                            // recomposites every frame).
                            let mut c = m.base_color;
                            if ui.color_edit_button_rgb(&mut c).changed() {
                                m.base_color = c;
                            }
                        }
                        Channel::Roughness => {
                            ui.add(egui::Slider::new(&mut m.roughness, 0.0..=max).fixed_decimals(2));
                        }
                        Channel::Metallic => {
                            ui.add(egui::Slider::new(&mut m.metallic, 0.0..=max).fixed_decimals(2));
                        }
                        Channel::Height => {
                            ui.add(egui::Slider::new(&mut m.height, -1.0..=1.0).fixed_decimals(2));
                        }
                        Channel::Normal => {
                            ui.add(egui::Slider::new(&mut m.normal_strength, 0.0..=2.0).fixed_decimals(2));
                        }
                        Channel::AmbientOcclusion => {
                            ui.add(egui::Slider::new(&mut m.ao, 0.0..=max).fixed_decimals(2));
                        }
                    });
                    ui.end_row();
                }
            });
        }
        PropertyTab::Mask => mask_editor(ui, layer),
        PropertyTab::Adjust => {
            ui.label(RichText::new("Levels, hue/saturation and blur are planned.").color(MUTED));
        }
    }
}

/// Hover help for each mask source.
fn source_help(s: &MaskSource) -> &'static str {
    match s {
        MaskSource::Paint => "Painted by hand: B paints, E erases, Ctrl+Z undoes a stroke",
        MaskSource::Noise { .. } => "Smooth fractal noise, seamless across UV seams",
        MaskSource::Grunge { .. } => "Blotchy warped noise for dirt, stains and rust patches",
        MaskSource::Edges { .. } => "Convex edges from the mesh curvature (edge wear)",
        MaskSource::Cavity { .. } => "Creases and cavities from the mesh curvature (dirt build-up)",
        MaskSource::Gradient { .. } => "Rises from the bottom of the mesh (dust, damp, splashes)",
    }
}

fn param(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, help: &str) {
    ui.label(RichText::new(label).color(DIM)).on_hover_text(help);
    ui.add(egui::Slider::new(v, range).fixed_decimals(2)).on_hover_text(help);
    ui.end_row();
}

fn mask_editor(ui: &mut Ui, layer: &mut Layer) {
    let mask: &mut Mask = &mut layer.mask;
    ui.horizontal(|ui| {
        ui.checkbox(&mut mask.enabled, "Enable mask");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let full = mask.components.len() >= Mask::MAX_COMPONENTS;
            ui.add_enabled_ui(!full, |ui| {
                ui.menu_button("+ Add", |ui| {
                    for preset in MaskSource::PRESETS {
                        let taken = preset.is_paint() && mask.has_paint();
                        let r = ui.add_enabled(!taken, egui::Button::new(preset.label())).on_hover_text(source_help(&preset));
                        if r.clicked() {
                            mask.add(preset);
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text(format!("A mask holds up to {} components", Mask::MAX_COMPONENTS));
            });
        });
    });
    if mask.components.is_empty() {
        ui.add_space(6.0);
        ui.label(RichText::new("No mask: the layer covers the whole surface.").color(MUTED));
        ui.label(
            RichText::new("Add generators (noise, grunge, edges, cavity, gradient) or Paint, and combine them.")
                .small()
                .color(MUTED),
        );
        return;
    }
    ui.label(RichText::new("Applied in order, top to bottom. The viewport's Mask view shows the result.").small().color(MUTED));
    ui.add_space(4.0);

    // (index, -1 up / +1 down / 0 remove)
    let mut action: Option<(usize, i32)> = None;
    let n = mask.components.len();
    for (i, c) in mask.components.iter_mut().enumerate() {
        egui::Frame::new().fill(BG2).corner_radius(4).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.checkbox(&mut c.enabled, RichText::new(c.source.label()).strong()).on_hover_text(source_help(&c.source));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if ui.small_button("✕").on_hover_text("Remove").clicked() {
                        action = Some((i, 0));
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new("▼").small()).clicked() {
                        action = Some((i, 1));
                    }
                    if ui.add_enabled(i > 0, egui::Button::new("▲").small()).clicked() {
                        action = Some((i, -1));
                    }
                    egui::ComboBox::from_id_salt(("mask_op", i)).selected_text(c.op.label()).width(86.0).show_ui(ui, |ui| {
                        for op in MaskOp::ALL {
                            ui.selectable_value(&mut c.op, op, op.label());
                        }
                    });
                });
            });
            ui.add_enabled_ui(c.enabled, |ui| {
                egui::Grid::new(("mask_params", i)).num_columns(2).spacing(vec2(10.0, 6.0)).show(ui, |ui| {
                    param(ui, "Opacity", &mut c.opacity, 0.0..=1.0, "How strongly this component applies");
                    match &mut c.source {
                        MaskSource::Paint => {}
                        MaskSource::Noise { scale, detail, level, contrast } => {
                            param(ui, "Scale", scale, 0.5..=64.0, "Pattern size (features per unit)");
                            param(ui, "Detail", detail, 1.0..=8.0, "Octaves of finer detail");
                            param(ui, "Level", level, 0.0..=1.0, "How much is covered");
                            param(ui, "Contrast", contrast, 0.0..=1.0, "Soft to hard-edged");
                        }
                        MaskSource::Grunge { scale, level, contrast, warp } => {
                            param(ui, "Scale", scale, 0.5..=32.0, "Pattern size (features per unit)");
                            param(ui, "Level", level, 0.0..=1.0, "How much is covered");
                            param(ui, "Contrast", contrast, 0.0..=1.0, "Soft to hard-edged");
                            param(ui, "Warp", warp, 0.0..=1.0, "How swirled the blotches are");
                        }
                        MaskSource::Edges { width, softness, breakup } | MaskSource::Cavity { width, softness, breakup } => {
                            param(ui, "Width", width, 0.0..=1.0, "How far the selection reaches from the sharpest areas");
                            param(ui, "Softness", softness, 0.0..=1.0, "Blur of the border");
                            param(ui, "Breakup", breakup, 0.0..=1.0, "Noise along the border, for worn and chipped looks");
                        }
                        MaskSource::Gradient { offset, softness, breakup } => {
                            param(ui, "Height", offset, -1.0..=1.0, "Where the gradient fades out (-1 bottom, 1 top)");
                            param(ui, "Softness", softness, 0.0..=1.0, "Length of the fade");
                            param(ui, "Breakup", breakup, 0.0..=1.0, "Noise along the fade");
                        }
                    }
                    ui.label(RichText::new("Invert").color(DIM));
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut c.invert, "");
                        if !c.source.is_paint() {
                            ui.add_space(8.0);
                            ui.label(RichText::new("Seed").color(DIM));
                            ui.add(egui::DragValue::new(&mut c.seed).range(0..=99_999));
                            if ui.small_button("New").on_hover_text("Random pattern").clicked() {
                                c.seed = c.seed.wrapping_mul(2_654_435_761).wrapping_add(12_345) % 100_000;
                            }
                        }
                    });
                    ui.end_row();
                });
                if c.source.is_paint() {
                    ui.label(RichText::new("B paints, E erases, Ctrl+Z undoes a stroke.").small().color(MUTED));
                }
            });
        });
        ui.add_space(4.0);
    }
    match action {
        Some((i, 0)) => {
            mask.components.remove(i);
        }
        Some((i, d)) => mask.components.swap(i, (i as i32 + d) as usize),
        None => {}
    }
}

// --- status bar --------------------------------------------------------------

pub fn status_bar(ui: &mut Ui, renderer: &str, project: &Project, state: &UiState) {
    ui.horizontal_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.5, GREEN);
        let s = |t: String| RichText::new(t).size(11.0).color(MUTED);
        ui.label(s(renderer.to_owned()));
        ui.separator();
        ui.label(s(format!("Texture Set {0} × {0}", project.texture_size)));
        ui.separator();
        ui.label(s(state.status.clone()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(s(format!("Umber {}", env!("CARGO_PKG_VERSION"))));
        });
    });
}
