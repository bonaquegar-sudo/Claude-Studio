use super::theme::{accent, rgb};
use super::App;
use crate::command::Command;
use crate::project::{Note, STEP};
use crate::render::PlayMode;
use eframe::egui::{self, pos2, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

// ponytail: fixed key range C0..C8 and zoom; add zoom/scroll-to-notes if people need more.
const LO: u8 = 12;
const HI: u8 = 108;
const KEY_H: f32 = 14.0;
const KEYS_W: f32 = 48.0;
const VEL_H: f32 = 60.0;
const PX_PER_TICK: f32 = 22.0 / STEP as f32;

#[derive(Clone, Copy)]
pub struct Drag {
    note: Note,
    resize: bool,
    origin: Pos2,
}

fn is_black(k: u8) -> bool {
    matches!(k % 12, 1 | 3 | 6 | 8 | 10)
}

fn key_name(k: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[(k % 12) as usize], k as i32 / 12 - 1)
}

fn remove_one(pattern: u32, n: &Note) -> Command {
    Command::RemoveNotes { pattern, channel: Some(n.channel), from: n.start, to: n.start + 1, key: Some(n.key) }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let Some(ch_id) = app.windows.piano_roll else { return };
    let pat_id = app.current_pattern;
    let (Some(ch), Some(pat)) = (app.project().channel(ch_id).cloned(), app.project().pattern(pat_id).cloned()) else {
        app.windows.piano_roll = None;
        return;
    };
    let mut open = true;
    egui::Window::new(format!("Piano roll — {} · {}", ch.name, pat.name))
        .id(egui::Id::new("piano_roll"))
        .open(&mut open)
        .default_size([900.0, 480.0])
        .default_pos([260.0, 140.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("pr_channel").selected_text(&ch.name).show_ui(ui, |ui| {
                    let chans: Vec<(u32, String)> = app.project().channels.iter().map(|c| (c.id, c.name.clone())).collect();
                    for (id, n) in chans {
                        if ui.selectable_label(id == ch_id, n).clicked() {
                            app.windows.piano_roll = Some(id);
                        }
                    }
                });
                ui.label("Ajuste:");
                for (label, t) in [("1/4", 96), ("1/8", 48), ("1/16", 24), ("1/32", 12)] {
                    ui.selectable_value(&mut app.pr_snap, t, label);
                }
                ui.label(RichText::new("Clic: nota · Arrastrar: mover/estirar · Clic derecho: borrar").small().weak());
            });
            let len = pat.length_steps * STEP;
            let width = len as f32 * PX_PER_TICK;
            let rows = (HI - LO + 1) as f32;
            let mut sa = egui::ScrollArea::both().id_salt("pr_scroll");
            if app.pr_scrolled_for != Some(ch_id) {
                // Center the view on this channel's notes (or C4) when it opens.
                app.pr_scrolled_for = Some(ch_id);
                let ks: Vec<u8> = pat.notes.iter().filter(|n| n.channel == ch_id).map(|n| n.key).collect();
                let mid = if ks.is_empty() { 60.0 } else { ks.iter().map(|&k| k as f32).sum::<f32>() / ks.len() as f32 };
                sa = sa.vertical_scroll_offset(((HI as f32 - mid) * KEY_H - 150.0).max(0.0));
            }
            sa.max_height(ui.available_height() - VEL_H - 8.0).show(ui, |ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(KEYS_W + width, rows * KEY_H), Sense::click_and_drag());
                let grid = Rect::from_min_max(pos2(rect.left() + KEYS_W, rect.top()), rect.max);
                let key_y = |k: u8| rect.top() + (HI - k) as f32 * KEY_H;
                let tick_x = |t: f32| grid.left() + t * PX_PER_TICK;
                let painter = ui.painter_at(rect);
                // Rows and keyboard.
                for k in LO..=HI {
                    let y = key_y(k);
                    let row = Rect::from_min_size(pos2(grid.left(), y), Vec2::new(width, KEY_H));
                    painter.rect_filled(row, 0.0, if is_black(k) { Color32::from_gray(38) } else { Color32::from_gray(48) });
                    let kr = Rect::from_min_size(pos2(rect.left(), y), Vec2::new(KEYS_W, KEY_H));
                    painter.rect_filled(kr.shrink(0.5), 1.0, if is_black(k) { Color32::from_gray(25) } else { Color32::from_gray(225) });
                    if k % 12 == 0 {
                        painter.text(kr.right_center() - Vec2::new(3.0, 0.0), egui::Align2::RIGHT_CENTER, key_name(k), egui::FontId::proportional(9.0), Color32::from_gray(60));
                        painter.line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(1.0, Color32::from_gray(25)));
                    }
                }
                // Vertical grid.
                let mut t = 0;
                while t <= len {
                    let c = if t % (STEP * 16) == 0 { 15 } else if t % (STEP * 4) == 0 { 28 } else { 36 };
                    painter.line_segment([pos2(tick_x(t as f32), grid.top()), pos2(tick_x(t as f32), grid.bottom())], Stroke::new(1.0, Color32::from_gray(c)));
                    t += app.pr_snap.max(1);
                }
                // Notes.
                let notes: Vec<Note> = pat.notes.iter().filter(|n| n.channel == ch_id).copied().collect();
                let note_rect = |n: &Note| Rect::from_min_size(pos2(tick_x(n.start as f32), key_y(n.key)), Vec2::new((n.len as f32 * PX_PER_TICK).max(3.0), KEY_H));
                let color = rgb(ch.color);
                let drag = app.pr_drag;
                for n in &notes {
                    let dragging = drag.is_some_and(|d| d.note == *n);
                    let r = note_rect(n);
                    painter.rect_filled(r.shrink(0.5), 2.0, if dragging { color.gamma_multiply(0.35) } else { color });
                    painter.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, Color32::from_black_alpha(120)), egui::StrokeKind::Inside);
                }
                let snap_t = app.pr_snap.max(1);
                let snap = |x: f32| -> u32 {
                    let t = ((x - grid.left()) / PX_PER_TICK).max(0.0) as u32;
                    t / snap_t * snap_t
                };
                let key_at = |y: f32| -> u8 { (HI as f32 - ((y - rect.top()) / KEY_H).floor()).clamp(LO as f32, HI as f32) as u8 };
                let pos = resp.interact_pointer_pos().or(resp.hover_pos());
                let hit = pos.and_then(|p| notes.iter().find(|n| note_rect(n).contains(p)).copied());

                // Ghost of the note being dragged.
                let moved = |d: Drag, p: Pos2| -> Note {
                    let mut n = d.note;
                    if d.resize {
                        let end = snap(p.x + snap_t as f32 * PX_PER_TICK * 0.5).max(n.start + snap_t);
                        n.len = end - n.start;
                    } else {
                        let dt = ((p.x - d.origin.x) / PX_PER_TICK / snap_t as f32).round() as i64 * snap_t as i64;
                        n.start = (n.start as i64 + dt).clamp(0, (len - 1) as i64) as u32;
                        n.key = key_at(p.y);
                    }
                    n
                };
                if let (Some(d), Some(p)) = (drag, pos) {
                    let g = note_rect(&moved(d, p));
                    painter.rect_stroke(g, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
                }

                if resp.drag_started() {
                    if let (Some(n), Some(p)) = (hit, pos) {
                        let resize = p.x > note_rect(&n).right() - 6.0;
                        app.pr_drag = Some(Drag { note: n, resize, origin: p });
                    }
                }
                if resp.drag_stopped() {
                    if let (Some(d), Some(p)) = (app.pr_drag.take(), pos) {
                        let n = moved(d, p);
                        if n != d.note {
                            app.pr_len = n.len;
                            let _ = app.exec(vec![remove_one(pat_id, &d.note), Command::AddNotes { pattern: pat_id, notes: vec![n] }]);
                        }
                    }
                }
                if resp.clicked() {
                    if let Some(p) = pos {
                        if hit.is_none() && grid.contains(p) {
                            let n = Note { channel: ch_id, start: snap(p.x), len: app.pr_len, key: key_at(p.y), velocity: 0.8 };
                            if n.start < len {
                                let _ = app.exec(vec![Command::AddNotes { pattern: pat_id, notes: vec![n] }]);
                            }
                        } else if let Some(n) = hit {
                            app.pr_len = n.len;
                        }
                    }
                }
                if resp.secondary_clicked() {
                    if let Some(n) = hit {
                        let _ = app.exec(vec![remove_one(pat_id, &n)]);
                    }
                }
                if hit.is_some_and(|n| pos.is_some_and(|p| p.x > note_rect(&n).right() - 6.0)) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                // Playhead.
                if app.playing() && app.mode == (PlayMode::Pattern { id: pat_id }) {
                    let x = tick_x((app.tick() % len as f64) as f32);
                    painter.line_segment([pos2(x, grid.top()), pos2(x, grid.bottom())], Stroke::new(1.5, accent(ui.ctx())));
                }

                // Velocity lane, scrolled with the grid horizontally.
                let _ = rect;
            });
            velocity_lane(app, ui, pat_id, ch_id, len);
        });
    if !open {
        app.windows.piano_roll = None;
        app.pr_scrolled_for = None;
    }
}

fn velocity_lane(app: &mut App, ui: &mut egui::Ui, pat_id: u32, ch_id: u32, len: u32) {
    let Some(pat) = app.project().pattern(pat_id).cloned() else { return };
    let notes: Vec<Note> = pat.notes.iter().filter(|n| n.channel == ch_id).copied().collect();
    let w = (len as f32 * PX_PER_TICK).min(ui.available_width() - KEYS_W);
    ui.horizontal(|ui| {
        ui.add_sized([KEYS_W - 6.0, VEL_H], egui::Label::new(RichText::new("Vel").small().weak()));
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, VEL_H), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, Color32::from_gray(30));
        let col = accent(ui.ctx());
        for n in &notes {
            let x = rect.left() + n.start as f32 * PX_PER_TICK + 2.0;
            let top = rect.bottom() - n.velocity * rect.height();
            p.line_segment([pos2(x, rect.bottom()), pos2(x, top)], Stroke::new(2.0, col));
            p.circle_filled(pos2(x, top), 3.0, col);
        }
        if let Some(pt) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let t = ((pt.x - rect.left()) / PX_PER_TICK).max(0.0);
                if let Some(n) = notes.iter().min_by_key(|n| ((n.start as f32 - t).abs()) as u32).copied() {
                    if (n.start as f32 - t).abs() < STEP as f32 {
                        let mut m = n;
                        m.velocity = ((rect.bottom() - pt.y) / rect.height()).clamp(0.05, 1.0);
                        if m != n {
                            let _ = app.exec_drag(vec![remove_one(pat_id, &n), Command::AddNotes { pattern: pat_id, notes: vec![m] }], &resp);
                        }
                    }
                }
            }
        }
    });
}
