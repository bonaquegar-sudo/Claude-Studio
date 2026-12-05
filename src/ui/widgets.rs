use crate::render::Meter;
use eframe::egui::{self, Color32, Pos2, Response, Sense, Stroke, Ui, Vec2};
use std::ops::RangeInclusive;

/// FL-style knob: drag vertically, double-click resets to `default`.
pub fn knob(ui: &mut Ui, value: &mut f32, range: RangeInclusive<f32>, default: f32, label: &str) -> Response {
    let size = 26.0;
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let (lo, hi) = (*range.start(), *range.end());
    if resp.dragged() {
        let d = -resp.drag_delta().y / 150.0 * (hi - lo);
        let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        *value = (*value + d * fine).clamp(lo, hi);
        resp.mark_changed();
    }
    if resp.double_clicked() {
        *value = default;
        resp.mark_changed();
    }
    let t = ((*value - lo) / (hi - lo)).clamp(0.0, 1.0);
    let p = ui.painter();
    let c = rect.center();
    let r = size * 0.42;
    let accent = super::theme::accent(ui.ctx());
    p.circle_filled(c, r, ui.visuals().widgets.inactive.bg_fill);
    p.circle_stroke(c, r, Stroke::new(1.0, Color32::from_gray(20)));
    let a0 = std::f32::consts::PI * 0.75;
    let ang = a0 + t * std::f32::consts::PI * 1.5;
    let pts: Vec<Pos2> = (0..=24).map(|i| {
        let a = a0 + (ang - a0) * i as f32 / 24.0;
        c + Vec2::angled(a) * (r + 2.0)
    }).collect();
    p.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
    p.line_segment([c, c + Vec2::angled(ang) * r * 0.8], Stroke::new(2.0, Color32::from_gray(220)));
    resp.on_hover_text(format!("{label}: {value:.2}"))
}

/// Vertical fader 0..1.25.
pub fn fader(ui: &mut Ui, value: &mut f32, height: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(18.0, height), Sense::click_and_drag());
    let max = 1.25;
    if resp.dragged() {
        *value = (*value - resp.drag_delta().y / height * max).clamp(0.0, max);
        resp.mark_changed();
    }
    if resp.double_clicked() {
        *value = 0.8;
        resp.mark_changed();
    }
    let p = ui.painter();
    p.rect_filled(rect.shrink2(Vec2::new(7.0, 0.0)), 2.0, Color32::from_gray(18));
    let y = rect.bottom() - (*value / max) * rect.height();
    let cap = egui::Rect::from_center_size(Pos2::new(rect.center().x, y), Vec2::new(18.0, 8.0));
    p.rect_filled(cap, 2.0, Color32::from_gray(190));
    p.line_segment([cap.left_center(), cap.right_center()], Stroke::new(1.0, Color32::from_gray(40)));
    resp.on_hover_text(format!("{:.1} dB", crate::dsp::lin_to_db(*value)))
}

/// Peak meter, green → yellow → red.
pub fn meter(ui: &mut Ui, m: &Meter, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 1.0, Color32::from_gray(15));
    let db = crate::dsp::lin_to_db(m.peak).max(-60.0);
    let t = (db + 60.0) / 60.0;
    let col = if db > -1.0 { Color32::from_rgb(230, 60, 60) } else if db > -9.0 { Color32::from_rgb(230, 200, 60) } else { Color32::from_rgb(70, 210, 120) };
    let mut r = rect;
    if size.y > size.x {
        r.min.y = rect.bottom() - rect.height() * t;
    } else {
        r.max.x = rect.left() + rect.width() * t;
    }
    if m.peak > 0.0 {
        p.rect_filled(r, 1.0, col);
    }
}

/// Channel-rack step. `alt` darkens alternate groups of 4 like FL.
pub fn step_button(ui: &mut Ui, on: bool, alt: bool, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 24.0), Sense::click());
    let base = if alt { Color32::from_gray(70) } else { Color32::from_gray(92) };
    let fill = if on { color } else if resp.hovered() { Color32::from_gray(115) } else { base };
    ui.painter().rect_filled(rect.shrink(1.0), 3.0, fill);
    if on {
        ui.painter().rect_filled(egui::Rect::from_min_size(rect.min + Vec2::new(3.0, 3.0), Vec2::new(12.0, 3.0)), 1.0, Color32::from_white_alpha(70));
    }
    resp
}

/// Small LED toggle (channel mute).
pub fn led(ui: &mut Ui, on: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::click());
    let c = if on { Color32::from_rgb(120, 230, 120) } else { Color32::from_gray(50) };
    ui.painter().circle_filled(rect.center(), 4.5, c);
    resp
}
