use super::theme::{accent, rgb};
use super::App;
use crate::command::Command;
use crate::project::{Clip, ClipSource, PALETTE, PPQ};
use crate::render::PlayMode;
use eframe::egui::{self, pos2, Color32, Rect, RichText, Sense, Stroke, Vec2};
use std::path::PathBuf;

const HEADER_W: f32 = 120.0;
const RULER_H: f32 = 20.0;
const ROW_H: f32 = 44.0;

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let p = app.project().clone();
    let bar = p.beats_per_bar as u32 * PPQ;
    let bars = ((p.song_len_ticks() / bar) + 8).max(32);
    let px_tick = app.pl_zoom / PPQ as f32;
    let width = bars as f32 * bar as f32 * px_tick;
    let height = RULER_H + p.tracks.len() as f32 * ROW_H;

    ui.horizontal(|ui| {
        ui.label(RichText::new("PLAYLIST").small().weak());
        ui.label(RichText::new("Clic: pegar patrón actual · Arrastrar: mover · Clic derecho: borrar · Ctrl+rueda: zoom · Suelta samples del navegador").small().weak());
    });
    if ui.rect_contains_pointer(ui.max_rect()) {
        let (zoom, ctrl) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.command));
        if ctrl && zoom != 0.0 {
            app.pl_zoom = (app.pl_zoom * if zoom > 0.0 { 1.15 } else { 1.0 / 1.15 }).clamp(4.0, 120.0);
        }
    }

    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(HEADER_W + width, height), Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let grid = Rect::from_min_max(pos2(rect.left() + HEADER_W, rect.top() + RULER_H), rect.max);
        let tick_x = |t: f32| grid.left() + t * px_tick;
        let x_tick = |x: f32| ((x - grid.left()) / px_tick).max(0.0);
        let row_y = |i: usize| grid.top() + i as f32 * ROW_H;

        // Ruler.
        let ruler = Rect::from_min_max(pos2(grid.left(), rect.top()), pos2(rect.right(), grid.top()));
        painter.rect_filled(ruler, 0.0, Color32::from_gray(34));
        for b in 0..bars {
            let x = tick_x((b * bar) as f32);
            painter.line_segment([pos2(x, rect.top()), pos2(x, grid.bottom())], Stroke::new(1.0, Color32::from_gray(if b % 4 == 0 { 22 } else { 36 })));
            if app.pl_zoom * p.beats_per_bar as f32 > 26.0 || b % 4 == 0 {
                painter.text(pos2(x + 3.0, rect.top() + 3.0), egui::Align2::LEFT_TOP, (b + 1).to_string(), egui::FontId::proportional(10.0), Color32::from_gray(160));
            }
        }
        // Tracks.
        for (i, t) in p.tracks.iter().enumerate() {
            let y = row_y(i);
            let row = Rect::from_min_size(pos2(grid.left(), y), Vec2::new(width, ROW_H));
            painter.rect_filled(row.shrink2(Vec2::new(0.0, 0.5)), 0.0, if i % 2 == 0 { Color32::from_gray(44) } else { Color32::from_gray(40) });
            let head = Rect::from_min_size(pos2(rect.left(), y), Vec2::new(HEADER_W, ROW_H));
            painter.rect_filled(head.shrink(1.0), 2.0, Color32::from_gray(56));
            painter.text(head.left_center() + Vec2::new(22.0, 0.0), egui::Align2::LEFT_CENTER, &t.name, egui::FontId::proportional(12.0), if t.mute { Color32::from_gray(110) } else { Color32::from_gray(220) });
            let led = egui::Rect::from_center_size(head.left_center() + Vec2::new(11.0, 0.0), Vec2::splat(12.0));
            painter.circle_filled(led.center(), 4.5, if t.mute { Color32::from_gray(50) } else { Color32::from_rgb(120, 230, 120) });
            if resp.clicked() && resp.interact_pointer_pos().is_some_and(|p| led.contains(p)) {
                let _ = app.exec(vec![Command::SetTrack { track: i, name: None, mute: Some(!t.mute) }]);
            }
        }

        // Clips.
        let clip_rect = |c: &Clip| Rect::from_min_size(pos2(tick_x(c.start as f32), row_y(c.track) + 2.0), Vec2::new(c.len as f32 * px_tick, ROW_H - 4.0));
        let pos = resp.interact_pointer_pos().or(resp.hover_pos());
        let hit = pos.and_then(|pt| p.clips.iter().rev().find(|c| clip_rect(c).contains(pt)).cloned());
        let drag_id = egui::Id::new("pl_drag");
        let dragging: Option<(u32, egui::Pos2)> = ui.data(|d| d.get_temp(drag_id));
        let snap = |t: f32| (t / PPQ as f32).round() as u32 * PPQ;
        for c in &p.clips {
            let mut r = clip_rect(c);
            if let (Some((id, origin)), Some(pt)) = (dragging, pos) {
                if id == c.id {
                    let dt = snap(x_tick(r.left() + pt.x - origin.x)) as f32 - c.start as f32;
                    let rows = ((pt.y - origin.y) / ROW_H).round();
                    r = r.translate(Vec2::new(dt * px_tick, rows * ROW_H));
                }
            }
            let (color, label) = match &c.source {
                ClipSource::Pattern { pattern } => {
                    let idx = p.patterns.iter().position(|x| x.id == *pattern).unwrap_or(0);
                    (rgb(PALETTE[idx % PALETTE.len()]), p.pattern(*pattern).map_or("?".to_string(), |x| x.name.clone()))
                }
                ClipSource::Audio { path, .. } => (Color32::from_rgb(120, 140, 160), path.file_stem().unwrap_or_default().to_string_lossy().to_string()),
            };
            painter.rect_filled(r, 3.0, color.gamma_multiply(0.45));
            painter.rect_stroke(r, 3.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            painter.text(r.left_top() + Vec2::new(4.0, 2.0), egui::Align2::LEFT_TOP, &label, egui::FontId::proportional(11.0), Color32::WHITE);
            let body = Rect::from_min_max(r.left_top() + Vec2::new(0.0, 15.0), r.right_bottom() - Vec2::new(0.0, 2.0));
            match &c.source {
                ClipSource::Pattern { pattern } => {
                    if let Some(pat) = p.pattern(*pattern) {
                        let plen = (pat.length_steps * crate::project::STEP) as f32;
                        let (lo, hi) = pat.notes.iter().fold((127u8, 0u8), |(a, b), n| (a.min(n.key), b.max(n.key)));
                        let span = hi.saturating_sub(lo).max(1) as f32;
                        let mut off = 0.0;
                        while off < c.len as f32 {
                            for n in &pat.notes {
                                let s = off + n.start as f32;
                                if s >= c.len as f32 {
                                    continue;
                                }
                                let x0 = r.left() + s * px_tick;
                                let x1 = x0 + (n.len as f32 * px_tick).max(1.5);
                                let y = body.bottom() - (n.key - lo) as f32 / span * body.height();
                                painter.line_segment([pos2(x0, y), pos2(x1.min(r.right()), y)], Stroke::new(1.5, color));
                            }
                            off += plen;
                        }
                    }
                }
                ClipSource::Audio { path, .. } => {
                    if let Some(s) = app.samples.get(path) {
                        let frames_per_tick = s.sr as f32 * 60.0 / p.tempo / PPQ as f32;
                        let cols = body.width().max(1.0) as usize;
                        for x in 0..cols {
                            let t0 = (x as f32 / px_tick * frames_per_tick) as usize;
                            let t1 = (((x + 1) as f32 / px_tick) * frames_per_tick) as usize;
                            let stride = ((t1 - t0) / 32).max(1);
                            let peak = s.data.get(t0..t1.min(s.data.len())).map_or(0.0, |d| d.iter().step_by(stride).fold(0.0f32, |m, v| m.max(v.abs())));
                            let h = peak.min(1.0) * body.height() * 0.5;
                            let cx = body.left() + x as f32;
                            painter.line_segment([pos2(cx, body.center().y - h), pos2(cx, body.center().y + h)], Stroke::new(1.0, color));
                        }
                    }
                }
            }
        }

        // Playhead.
        if app.mode == PlayMode::Song {
            let x = tick_x(app.tick() as f32);
            painter.line_segment([pos2(x, rect.top()), pos2(x, grid.bottom())], Stroke::new(1.5, accent(ui.ctx())));
        }

        // Interaction.
        if let Some(pt) = pos {
            if resp.drag_started() {
                if let Some(c) = &hit {
                    ui.data_mut(|d| d.insert_temp(drag_id, (c.id, pt)));
                }
            }
            if resp.drag_stopped() {
                if let Some((id, origin)) = dragging {
                    ui.data_mut(|d| d.remove::<(u32, egui::Pos2)>(drag_id));
                    if let Some(c) = p.clips.iter().find(|c| c.id == id) {
                        let start = snap(x_tick(clip_rect(c).left() + pt.x - origin.x));
                        let track = (c.track as i64 + ((pt.y - origin.y) / ROW_H).round() as i64).clamp(0, p.tracks.len() as i64 - 1) as usize;
                        if start != c.start || track != c.track {
                            let _ = app.exec(vec![Command::MoveClip { id, track, start }]);
                        }
                    }
                }
            }
            if resp.clicked() && hit.is_none() {
                if ruler.contains(pt) {
                    app.set_mode(PlayMode::Song);
                    app.seek(snap(x_tick(pt.x)) as f64);
                } else if grid.contains(pt) {
                    let track = ((pt.y - grid.top()) / ROW_H) as usize;
                    let start = (x_tick(pt.x) / bar as f32).floor() as u32 * bar;
                    let _ = app.exec(vec![Command::AddClip { track, start, len: None, source: ClipSource::Pattern { pattern: app.current_pattern } }]);
                }
            }
            if resp.secondary_clicked() {
                if let Some(c) = &hit {
                    let _ = app.exec(vec![Command::RemoveClip { id: c.id }]);
                }
            }
        }
        // Samples dropped from the browser become audio clips.
        if let Some(path) = resp.dnd_release_payload::<PathBuf>() {
            if let Some(pt) = ui.ctx().pointer_interact_pos() {
                if grid.contains(pt) {
                    let track = ((pt.y - grid.top()) / ROW_H) as usize;
                    let start = snap(x_tick(pt.x));
                    let len = match crate::dsp::sampler::decode_file(&path) {
                        Ok(s) => ((s.data.len() as f32 / s.sr as f32) * p.tempo / 60.0 * PPQ as f32).ceil() as u32,
                        Err(e) => {
                            app.notify(e);
                            0
                        }
                    };
                    if len > 0 {
                        let _ = app.exec(vec![Command::AddClip { track, start, len: Some(len), source: ClipSource::Audio { path: (*path).clone(), offset: 0 } }]);
                    }
                }
            }
        }
    });
}
