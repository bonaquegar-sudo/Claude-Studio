use crate::settings::Settings;
use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn shade(c: Color32, f: f32) -> Color32 {
    let m = |x: u8| ((x as f32 * f).clamp(0.0, 255.0)) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// FL-like dark grey theme, tinted by the user's background and accent.
pub fn apply(ctx: &egui::Context, s: &Settings) {
    let bg = rgb(s.background);
    let accent = rgb(s.accent);
    ctx.set_zoom_factor(s.ui_scale.clamp(0.5, 3.0));
    ctx.style_mut(|st| {
        let v = &mut st.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = bg;
        v.window_fill = shade(bg, 1.12);
        v.extreme_bg_color = shade(bg, 0.6);
        v.faint_bg_color = shade(bg, 1.06);
        v.window_stroke = Stroke::new(1.0, shade(bg, 0.5));
        v.selection.bg_fill = shade(accent, 0.55);
        v.selection.stroke = Stroke::new(1.0, accent);
        v.hyperlink_color = accent;
        v.widgets.noninteractive.bg_fill = shade(bg, 1.1);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, shade(bg, 0.7));
        v.widgets.inactive.bg_fill = shade(bg, 1.35);
        v.widgets.inactive.weak_bg_fill = shade(bg, 1.25);
        v.widgets.hovered.bg_fill = shade(bg, 1.6);
        v.widgets.hovered.weak_bg_fill = shade(bg, 1.5);
        v.widgets.active.bg_fill = shade(accent, 0.7);
        v.widgets.active.weak_bg_fill = shade(accent, 0.6);
        let f = s.font_size.clamp(8.0, 24.0);
        st.text_styles.insert(TextStyle::Body, FontId::proportional(f));
        st.text_styles.insert(TextStyle::Button, FontId::proportional(f));
        st.text_styles.insert(TextStyle::Small, FontId::proportional(f * 0.8));
        st.text_styles.insert(TextStyle::Heading, FontId::proportional(f * 1.3));
        st.text_styles.insert(TextStyle::Monospace, FontId::monospace(f));
        st.spacing.item_spacing = egui::vec2(6.0, 4.0);
    });
}

pub fn accent(ctx: &egui::Context) -> Color32 {
    ctx.style().visuals.selection.stroke.color
}
