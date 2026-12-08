use egui::{Align2, Color32, CornerRadius, FontId, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::theme::*;

/// Small uppercase section header with an underline, as in the design.
pub fn section_header(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(text).size(11.0).strong().color(DIM));
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, BORDER));
    ui.add_space(6.0);
}

/// A row of equal-width segment buttons; returns the clicked index.
pub fn segmented(ui: &mut Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let h = 26.0;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, BG2);
    let seg = w / labels.len() as f32;
    let mut clicked = None;
    for (i, label) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(pos2(rect.left() + i as f32 * seg, rect.top()), vec2(seg, h)).shrink(2.0);
        let resp = ui.interact(r, ui.scope_id().with(("seg", label)), Sense::click());
        let active = i == selected;
        if active {
            ui.painter().rect_filled(r, 3.0, BG4);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 3.0, BG3);
        }
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(11.0),
            if active { TEXT } else { DIM },
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Rounded "chip" toggle.
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(11.0), Color32::WHITE);
    let size = vec2(galley.size().x + 16.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if on {
        ACCENT_DIM
    } else if resp.hovered() {
        BG3
    } else {
        BG2
    };
    ui.painter().rect_filled(rect, 11.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(11.0), if on { Color32::WHITE } else { DIM });
    resp
}

/// Square tool button with a shortcut letter.
pub fn tool_button(ui: &mut Ui, key: &str, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let fill = if active {
        ACCENT_DIM
    } else if resp.hovered() {
        BG3
    } else {
        BG2
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        key,
        FontId::proportional(13.0),
        if active { Color32::WHITE } else { DIM },
    );
    resp
}

/// Primary (accent) button.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).strong().color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(4)),
    )
}

/// Material swatch drawn as a shaded sphere (light → dark radial falloff).
pub fn swatch(ui: &mut Ui, light: Color32, dark: Color32, selected: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, BG0);
    if selected {
        p.rect_stroke(rect, 6.0, Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, BG4), egui::StrokeKind::Inside);
    }
    let c = rect.center();
    let r = size * 0.38;
    // Concentric discs offset toward the light give a cheap sphere shading.
    let steps = 14;
    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let rr = r * (1.0 - t * 0.85);
        let off = vec2(-0.22, -0.25) * r * t;
        p.circle_filled(c + off, rr, lerp_color(dark, light, t.powf(0.8)));
    }
    resp
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Visibility "eye" toggle.
pub fn eye_toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let c = rect.center();
    let col = if *on { DIM } else { MUTED };
    let p = ui.painter();
    let pts: Vec<_> = (0..=24)
        .map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            c + vec2(a.cos() * 7.0, a.sin() * 4.0)
        })
        .collect();
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.25, col)));
    if *on {
        p.circle_filled(c, 2.5, col);
    } else {
        p.line_segment([c + vec2(-7.0, 5.0), c + vec2(7.0, -5.0)], Stroke::new(1.25, col));
    }
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp
}

/// Library tile showing a texture thumbnail (or a spinner while it loads).
pub fn image_tile(ui: &mut Ui, tex: Option<egui::TextureId>, selected: bool, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, BG0);
    match tex {
        Some(tex) => {
            let inner = rect.shrink(3.0);
            p.add(
                egui::epaint::RectShape::filled(inner, 4.0, Color32::WHITE)
                    .with_texture(tex, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))),
            );
        }
        None => {
            let s = 16.0;
            ui.put(egui::Rect::from_center_size(rect.center(), Vec2::splat(s)), egui::Spinner::new().size(s));
        }
    }
    let p = ui.painter();
    if selected {
        p.rect_stroke(rect, 6.0, Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, BG4), egui::StrokeKind::Inside);
    }
    resp
}
