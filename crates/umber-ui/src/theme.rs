//! Umber's egui theme. Colours mirror the "Design Tokens" frame in
//! `design/Umber-UI.figcraft`; keep the two in sync.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const BG0: Color32 = hex(0x121316);
pub const BG1: Color32 = hex(0x1A1C20);
pub const BG2: Color32 = hex(0x22252A);
pub const BG3: Color32 = hex(0x2C3036);
pub const BG4: Color32 = hex(0x363B43);
pub const BORDER: Color32 = hex(0x2F333A);
pub const TEXT: Color32 = hex(0xE6E8EB);
pub const DIM: Color32 = hex(0xA0A6AE);
pub const MUTED: Color32 = hex(0x6C727B);
pub const ACCENT: Color32 = hex(0x3B82F6);
pub const ACCENT_DIM: Color32 = hex(0x1D4ED8);
pub const SKY: Color32 = hex(0x38BDF8);
pub const CYAN: Color32 = hex(0x06B6D4);
pub const INDIGO: Color32 = hex(0x818CF8);
pub const PINK: Color32 = hex(0xF472B6);
pub const WARN: Color32 = hex(0xE8A33D);
pub const RED: Color32 = hex(0xE5534B);
pub const GREEN: Color32 = hex(0x4CC38A);

pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG1;
    v.window_fill = BG1;
    v.extreme_bg_color = BG0;
    v.faint_bg_color = BG2;
    v.code_bg_color = BG0;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(5);
    v.selection.bg_fill = ACCENT_DIM;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.hyperlink_color = SKY;
    v.warn_fg_color = WARN;
    v.error_fg_color = RED;

    let r = CornerRadius::same(4);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG1;
    w.noninteractive.weak_bg_fill = BG1;
    w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = BG3;
    w.inactive.weak_bg_fill = BG2;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = BG4;
    w.hovered.weak_bg_fill = BG3;
    w.hovered.bg_stroke = Stroke::new(1.0, BG4);
    w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    w.hovered.corner_radius = r;
    w.active.bg_fill = ACCENT;
    w.active.weak_bg_fill = BG4;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.fg_stroke = Stroke::new(1.0, TEXT);
    w.active.corner_radius = r;
    w.open.bg_fill = BG3;
    w.open.weak_bg_fill = BG3;
    w.open.corner_radius = r;

    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.spacing.slider_width = 150.0;
        s.text_styles = [
            (TextStyle::Small, FontId::new(10.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(11.0, FontFamily::Monospace)),
        ]
        .into();
    });
}
