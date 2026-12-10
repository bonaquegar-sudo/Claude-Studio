use super::App;
use crate::command::Command;
use crate::project::*;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke};

/// Every numeric effect field an automation lane can move.
const PARAMS: [&str; 19] = [
    "low_db", "mid_db", "high_db", "threshold_db", "ratio", "attack_ms", "release_ms", "size", "mix", "time_beats", "feedback", "drive", "cutoff",
    "resonance", "rate", "depth", "ceiling_db", "bits", "downsample",
];

/// Range of a lane's value in the editor (inside what the command accepts).
fn range(t: &AutoTarget) -> (f32, f32) {
    match t {
        AutoTarget::TrackVolume { .. } | AutoTarget::ChannelVolume { .. } => (0.0, 1.5),
        AutoTarget::TrackPan { .. } | AutoTarget::ChannelPan { .. } => (-1.0, 1.0),
        AutoTarget::Effect { param, .. } => match param.as_str() {
            "low_db" | "mid_db" | "high_db" => (-24.0, 24.0),
            "threshold_db" => (-60.0, 0.0),
            "ratio" => (1.0, 20.0),
            "attack_ms" => (0.1, 200.0),
            "release_ms" => (5.0, 1000.0),
            "time_beats" => (0.0625, 4.0),
            "feedback" => (0.0, 0.95),
            "cutoff" => (20.0, 20000.0),
            "rate" => (0.05, 10.0),
            "ceiling_db" => (-24.0, 0.0),
            "bits" => (1.0, 16.0),
            "downsample" => (1.0, 64.0),
            _ => (0.0, 1.0),
        },
    }
}

fn label(p: &Project, t: &AutoTarget) -> String {
    let track = |i: usize| p.mixer.get(i).map_or("?".into(), |m| m.name.clone());
    let chan = |id: u32| p.channel(id).map_or("?".into(), |c| c.name.clone());
    match t {
        AutoTarget::TrackVolume { track: i } => format!("Mezclador {}: volumen", track(*i)),
        AutoTarget::TrackPan { track: i } => format!("Mezclador {}: paneo", track(*i)),
        AutoTarget::ChannelVolume { channel } => format!("Canal {}: volumen", chan(*channel)),
        AutoTarget::ChannelPan { channel } => format!("Canal {}: paneo", chan(*channel)),
        AutoTarget::Effect { track: i, index, param } => format!("Mezclador {} · efecto {}: {param}", track(*i), index + 1),
    }
}

/// The target's value without automation (where a new lane starts).
fn base(p: &Project, t: &AutoTarget) -> f32 {
    match t {
        AutoTarget::TrackVolume { track } => p.mixer[*track].volume,
        AutoTarget::TrackPan { track } => p.mixer[*track].pan,
        AutoTarget::ChannelVolume { channel } => p.channel(*channel).map_or(0.8, |c| c.volume),
        AutoTarget::ChannelPan { channel } => p.channel(*channel).map_or(0.0, |c| c.pan),
        AutoTarget::Effect { track, index, param } => {
            let mut e = p.mixer[*track].effects[*index].clone();
            param_mut(&mut e, param).map_or(0.0, |v| *v)
        }
    }
}

fn candidates(p: &Project) -> Vec<AutoTarget> {
    let mut v = vec![];
    for t in 0..p.mixer.len() {
        v.push(AutoTarget::TrackVolume { track: t });
        v.push(AutoTarget::TrackPan { track: t });
    }
    for c in &p.channels {
        v.push(AutoTarget::ChannelVolume { channel: c.id });
        v.push(AutoTarget::ChannelPan { channel: c.id });
    }
    for (t, m) in p.mixer.iter().enumerate() {
        for (i, e) in m.effects.iter().enumerate() {
            for name in PARAMS {
                if param_mut(&mut e.clone(), name).is_some() {
                    v.push(AutoTarget::Effect { track: t, index: i, param: name.into() });
                }
            }
        }
    }
    v.retain(|t| !p.automation.iter().any(|a| &a.target == t));
    v
}

fn set(target: AutoTarget, points: Vec<AutoPoint>) -> Command {
    Command::SetAutomation { target, points }
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut open = true;
    let p = app.project().clone();
    egui::Window::new("Automatización").id(egui::Id::new("automation")).open(&mut open).default_width(700.0).show(ctx, |ui| {
        let sel = app.windows.auto_lane.min(p.automation.len().saturating_sub(1));
        ui.horizontal(|ui| {
            let current = p.automation.get(sel).map_or("Sin carriles".into(), |a| label(&p, &a.target));
            egui::ComboBox::from_id_salt("lane").width(320.0).selected_text(current).show_ui(ui, |ui| {
                for (i, a) in p.automation.iter().enumerate() {
                    ui.selectable_value(&mut app.windows.auto_lane, i, label(&p, &a.target));
                }
            });
            ui.menu_button("+ Nuevo carril", |ui| {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for t in candidates(&p) {
                        if ui.button(label(&p, &t)).clicked() {
                            let v = base(&p, &t);
                            let end = p.song_len_ticks().max(4 * p.beats_per_bar as u32 * PPQ);
                            if app.exec(vec![set(t, vec![AutoPoint { tick: 0, value: v }, AutoPoint { tick: end, value: v }])]).is_ok() {
                                app.windows.auto_lane = p.automation.len();
                            }
                            ui.close();
                        }
                    }
                });
            });
            if let Some(a) = p.automation.get(sel) {
                if ui.button("Borrar carril").clicked() {
                    let _ = app.exec(vec![set(a.target.clone(), vec![])]);
                }
            }
        });
        let Some(lane) = p.automation.get(sel) else {
            ui.label("Crea un carril para mover volumen, paneo o un parámetro de efecto a lo largo de la canción.");
            return;
        };
        ui.small("Clic: añadir punto · Arrastrar: mover · Clic derecho: borrar punto");
        editor(app, ui, &p, lane);
    });
    if !open {
        app.windows.automation = false;
    }
}

fn editor(app: &mut App, ui: &mut egui::Ui, p: &Project, lane: &Automation) {
    let (lo, hi) = range(&lane.target);
    let bar = p.beats_per_bar as u32 * PPQ;
    let end = p.song_len_ticks().max(lane.points.last().map_or(0, |pt| pt.tick)).max(4 * bar) + bar;
    let (resp, painter) = ui.allocate_painter(egui::vec2(ui.available_width(), 160.0), Sense::click_and_drag());
    let r = resp.rect;
    let to_pos = |pt: &AutoPoint| Pos2::new(r.left() + pt.tick as f32 / end as f32 * r.width(), r.bottom() - (pt.value - lo) / (hi - lo) * r.height());
    let from_pos = |pos: Pos2| AutoPoint {
        tick: ((pos.x - r.left()) / r.width() * end as f32 / STEP as f32).round().max(0.0) as u32 * STEP,
        value: (lo + (r.bottom() - pos.y) / r.height() * (hi - lo)).clamp(lo, hi),
    };
    painter.rect_filled(r, 2.0, ui.visuals().extreme_bg_color);
    for b in (0..end).step_by(bar as usize) {
        let x = r.left() + b as f32 / end as f32 * r.width();
        painter.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], Stroke::new(1.0, ui.visuals().faint_bg_color));
    }
    let accent = super::theme::accent(ui.ctx());
    let pos: Vec<Pos2> = lane.points.iter().map(to_pos).collect();
    painter.add(egui::Shape::line(pos.clone(), Stroke::new(2.0, accent)));
    let near = |at: Pos2| pos.iter().position(|q| q.distance(at) < 8.0);
    for q in &pos {
        painter.circle_filled(*q, 4.0, Color32::WHITE);
    }
    let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
    if let Some(at) = pointer {
        if resp.hovered() {
            let pt = from_pos(at);
            painter.text(r.left_top() + egui::vec2(6.0, 4.0), egui::Align2::LEFT_TOP, format!("{:.2} · compás {:.2}", pt.value, pt.tick as f32 / bar as f32 + 1.0), egui::FontId::proportional(11.0), ui.visuals().text_color());
        }
    }
    let drag_id = resp.id.with("dragging");
    let mut points = lane.points.clone();
    let changed = if resp.drag_started() {
        let at = pointer.unwrap_or_default();
        let i = near(at).unwrap_or_else(|| {
            points.push(from_pos(at));
            points.len() - 1
        });
        ui.data_mut(|d| d.insert_temp(drag_id, i));
        true
    } else if resp.dragged() {
        let i: Option<usize> = ui.data(|d| d.get_temp(drag_id));
        match (i, pointer) {
            (Some(i), Some(at)) if i < points.len() => {
                points[i] = from_pos(at);
                true
            }
            _ => false,
        }
    } else if resp.clicked() && pointer.is_some_and(|at| near(at).is_none()) {
        points.push(from_pos(pointer.unwrap()));
        true
    } else if resp.secondary_clicked() {
        match pointer.and_then(near) {
            Some(i) => {
                points.remove(i);
                true
            }
            None => false,
        }
    } else {
        false
    };
    if changed {
        // Keep the dragged point's index valid after the command sorts by tick.
        if let Some(i) = ui.data(|d| d.get_temp::<usize>(drag_id)).filter(|i| *i < points.len()) {
            let moved = points[i].clone();
            let mut sorted = points.clone();
            sorted.sort_by_key(|pt| pt.tick);
            if let Some(j) = sorted.iter().position(|pt| *pt == moved) {
                ui.data_mut(|d| d.insert_temp(drag_id, j));
            }
        }
        let _ = app.exec_drag(vec![set(lane.target.clone(), points)], &resp);
    }
}
