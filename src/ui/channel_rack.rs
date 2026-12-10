use super::theme::rgb;
use super::{widgets, App};
use crate::command::Command;
use crate::project::{presets, Channel, DrumKind, Instrument, Note, Wave, STEP};
use eframe::egui::{self, Color32, RichText, Sense, Vec2};

fn set_channel(id: u32) -> Command {
    Command::SetChannel { id, name: None, instrument: None, volume: None, pan: None, mute: None, mixer_track: None }
}

/// A plain channel-rack step: on the 1/16 grid, one step long, key 60.
pub fn is_step(n: &Note) -> bool {
    n.start % STEP == 0 && n.len == STEP && n.key == 60
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut open = true;
    let pat_id = app.current_pattern;
    let Some(pat) = app.project().pattern(pat_id).cloned() else { return };
    let title = format!("Channel rack — {}", pat.name);
    egui::Window::new(title).id(egui::Id::new("channel_rack")).open(&mut open).default_pos([220.0, 70.0]).default_width(800.0).resizable(true).show(ctx, |ui| {
        let channels: Vec<Channel> = app.project().channels.clone();
        let tick = app.tick();
        let len_ticks = (pat.length_steps * STEP) as f64;
        let playing_step = (app.playing() && app.mode == crate::render::PlayMode::Pattern { id: pat_id }).then(|| ((tick % len_ticks) / STEP as f64) as u32);
        egui::ScrollArea::both().auto_shrink([false, true]).max_height(520.0).show(ui, |ui| {
            for ch in &channels {
                ui.horizontal(|ui| {
                    if widgets::led(ui, !ch.mute).on_hover_text("Silenciar").clicked() {
                        let mut c = set_channel(ch.id);
                        if let Command::SetChannel { mute, .. } = &mut c {
                            *mute = Some(!ch.mute);
                        }
                        let _ = app.exec(vec![c]);
                    }
                    let mut pan = ch.pan;
                    let r = widgets::knob(ui, &mut pan, -1.0..=1.0, 0.0, "Pan");
                    if r.changed() {
                        let mut c = set_channel(ch.id);
                        if let Command::SetChannel { pan: p, .. } = &mut c {
                            *p = Some(pan);
                        }
                        let _ = app.exec_drag(vec![c], &r);
                    }
                    let mut vol = ch.volume;
                    let r = widgets::knob(ui, &mut vol, 0.0..=1.25, 0.8, "Volumen");
                    if r.changed() {
                        let mut c = set_channel(ch.id);
                        if let Command::SetChannel { volume, .. } = &mut c {
                            *volume = Some(vol);
                        }
                        let _ = app.exec_drag(vec![c], &r);
                    }
                    let mut mt = ch.mixer_track;
                    let max = app.project().mixer.len() - 1;
                    if ui.add(egui::DragValue::new(&mut mt).range(0..=max)).on_hover_text("Pista del mezclador").changed() {
                        let mut c = set_channel(ch.id);
                        if let Command::SetChannel { mixer_track, .. } = &mut c {
                            *mixer_track = Some(mt);
                        }
                        let _ = app.exec(vec![c]);
                    }
                    let color = rgb(ch.color);
                    let name = egui::Button::new(RichText::new(&ch.name).color(Color32::BLACK)).fill(color).min_size(Vec2::new(110.0, 22.0));
                    let r = ui.add(name).on_hover_text("Clic: instrumento · Clic derecho: más");
                    if r.clicked() {
                        app.windows.instrument = Some(ch.id);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Piano roll").clicked() {
                            app.windows.piano_roll = Some(ch.id);
                            ui.close();
                        }
                        if ui.button("Borrar pasos").clicked() {
                            let _ = app.exec(vec![Command::RemoveNotes { pattern: pat_id, channel: Some(ch.id), from: 0, to: u32::MAX, key: None }]);
                            ui.close();
                        }
                        if ui.button("Eliminar canal").clicked() {
                            let _ = app.exec(vec![Command::RemoveChannel { id: ch.id }]);
                            ui.close();
                        }
                    });

                    let notes: Vec<&Note> = pat.notes.iter().filter(|n| n.channel == ch.id).collect();
                    if notes.iter().all(|n| is_step(n)) {
                        for s in 0..pat.length_steps {
                            let on = notes.iter().any(|n| n.start == s * STEP);
                            let col = if playing_step == Some(s) { Color32::WHITE } else { color };
                            if widgets::step_button(ui, on, (s / 4) % 2 == 1, col).clicked() {
                                let _ = app.exec(vec![Command::ToggleStep { pattern: pat_id, channel: ch.id, step: s }]);
                            }
                        }
                    } else {
                        // Melodic content: mini piano-roll preview, click opens the piano roll.
                        let w = pat.length_steps as f32 * 18.0;
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
                        let p = ui.painter();
                        p.rect_filled(rect, 3.0, Color32::from_gray(40));
                        let (lo, hi) = notes.iter().fold((127u8, 0u8), |(a, b), n| (a.min(n.key), b.max(n.key)));
                        let span = (hi - lo).max(1) as f32;
                        for n in &notes {
                            let x0 = rect.left() + n.start as f32 / (pat.length_steps * STEP) as f32 * w;
                            let x1 = x0 + (n.len as f32 / (pat.length_steps * STEP) as f32 * w).max(2.0);
                            let y = rect.bottom() - 3.0 - (n.key - lo) as f32 / span * (rect.height() - 6.0);
                            p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], egui::Stroke::new(2.0, color));
                        }
                        if r.on_hover_text("Abrir piano roll").clicked() {
                            app.windows.piano_roll = Some(ch.id);
                        }
                    }
                });
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.menu_button("+ Canal", |ui| {
                for (name, inst) in presets() {
                    if ui.button(name).clicked() {
                        let _ = app.exec(vec![Command::AddChannel { name: name.into(), instrument: inst, mixer_track: None }]);
                        ui.close();
                    }
                }
            });
            ui.label("Pasos:");
            let mut len = pat.length_steps;
            if ui.add(egui::DragValue::new(&mut len).range(1..=1024)).changed() {
                let _ = app.exec(vec![Command::SetPattern { id: pat_id, name: None, length_steps: Some(len) }]);
            }
            let mut swing = app.project().swing;
            let r = ui.add(egui::Slider::new(&mut swing, 0.0..=1.0).text("Swing"));
            if r.changed() {
                let _ = app.exec_drag(vec![Command::SetSwing { amount: swing }], &r);
            }
        });
    });
    app.windows.channel_rack = open;
}

const WAVES: [(Wave, &str); 5] = [(Wave::Sine, "Seno"), (Wave::Saw, "Sierra"), (Wave::Square, "Cuadrada"), (Wave::Triangle, "Triángulo"), (Wave::Noise, "Ruido")];
const DRUMS: [(DrumKind, &str); 6] = [
    (DrumKind::Kick, "Kick"),
    (DrumKind::Snare, "Snare"),
    (DrumKind::Clap, "Clap"),
    (DrumKind::HatClosed, "Hat cerrado"),
    (DrumKind::HatOpen, "Hat abierto"),
    (DrumKind::Bass808, "808"),
];

/// Instrument panel for one channel (FL's channel settings window).
pub fn instrument_window(app: &mut App, ctx: &egui::Context) {
    let Some(id) = app.windows.instrument else { return };
    let Some(ch) = app.project().channel(id).cloned() else {
        app.windows.instrument = None;
        return;
    };
    let mut open = true;
    egui::Window::new(format!("Instrumento — {}", ch.name)).id(egui::Id::new("instrument")).open(&mut open).default_width(360.0).show(ctx, |ui| {
        let mut name = ch.name.clone();
        let r = ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.text_edit_singleline(&mut name)
        });
        if r.inner.lost_focus() && name != ch.name {
            let mut c = set_channel(id);
            if let Command::SetChannel { name: n, .. } = &mut c {
                *n = Some(name);
            }
            let _ = app.exec(vec![c]);
        }
        ui.separator();
        let mut inst = ch.instrument.clone();
        let mut changed: Option<egui::Response> = None;
        let mut knob = |ui: &mut egui::Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, def: f32, label: &str| {
            ui.vertical(|ui| {
                let r = widgets::knob(ui, v, range, def, label);
                ui.label(RichText::new(label).small());
                if r.changed() {
                    changed = Some(r);
                }
            });
        };
        match &mut inst {
            Instrument::Synth(p) => {
                let mut combo_changed = false;
                ui.horizontal(|ui| {
                    for (i, w) in [&mut p.osc1, &mut p.osc2].into_iter().enumerate() {
                        let cur = WAVES.iter().find(|x| x.0 == *w).map_or("?", |x| x.1);
                        egui::ComboBox::from_id_salt(("osc", i)).selected_text(format!("OSC{} {cur}", i + 1)).show_ui(ui, |ui| {
                            for (wv, label) in WAVES {
                                if ui.selectable_value(w, wv, label).clicked() {
                                    combo_changed = true;
                                }
                            }
                        });
                    }
                });
                ui.horizontal(|ui| {
                    knob(ui, &mut p.osc2_detune, -24.0..=24.0, 0.07, "Detune");
                    knob(ui, &mut p.osc_mix, 0.0..=1.0, 0.4, "Mezcla");
                    knob(ui, &mut p.cutoff, 20.0..=20000.0, 3000.0, "Cutoff");
                    knob(ui, &mut p.resonance, 0.0..=1.0, 0.2, "Reso");
                });
                ui.horizontal(|ui| {
                    knob(ui, &mut p.attack, 0.0..=4.0, 0.005, "Attack");
                    knob(ui, &mut p.decay, 0.0..=4.0, 0.3, "Decay");
                    knob(ui, &mut p.sustain, 0.0..=1.0, 0.6, "Sustain");
                    knob(ui, &mut p.release, 0.0..=4.0, 0.25, "Release");
                });
                if combo_changed {
                    let mut c = set_channel(id);
                    if let Command::SetChannel { instrument, .. } = &mut c {
                        *instrument = Some(Instrument::Synth(p.clone()));
                    }
                    let _ = app.exec(vec![c]);
                }
            }
            Instrument::Drum { kind, tune, decay } => {
                let mut combo_changed = false;
                let cur = DRUMS.iter().find(|x| x.0 == *kind).map_or("?", |x| x.1);
                egui::ComboBox::from_id_salt("drum").selected_text(cur).show_ui(ui, |ui| {
                    for (k, label) in DRUMS {
                        if ui.selectable_value(kind, k, label).clicked() {
                            combo_changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    knob(ui, tune, 0.25..=4.0, 1.0, "Afinación");
                    knob(ui, decay, 0.1..=4.0, 1.0, "Decay");
                });
                if combo_changed {
                    let mut c = set_channel(id);
                    if let Command::SetChannel { instrument, .. } = &mut c {
                        *instrument = Some(Instrument::Drum { kind: *kind, tune: *tune, decay: *decay });
                    }
                    let _ = app.exec(vec![c]);
                }
            }
            Instrument::Plugin { path, .. } => {
                ui.label(RichText::new(path.file_stem().unwrap_or_default().to_string_lossy()).strong());
                ui.label(RichText::new(path.display().to_string()).small().weak());
                if ui.button("Abrir ventana del plugin").clicked() {
                    app.open_plugin_editor(id);
                }
            }
            Instrument::Sampler { path, root_key } => {
                ui.label(path.display().to_string());
                let mut new = None;
                if ui.button("Cambiar sample…").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Audio", &["wav", "mp3", "flac", "ogg", "aif", "aiff"]).pick_file() {
                        new = Some(Instrument::Sampler { path: p, root_key: *root_key });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Nota raíz");
                    let mut k = *root_key as u32;
                    if ui.add(egui::DragValue::new(&mut k).range(0..=127)).changed() {
                        new = Some(Instrument::Sampler { path: path.clone(), root_key: k as u8 });
                    }
                });
                if let Some(i) = new {
                    let mut c = set_channel(id);
                    if let Command::SetChannel { instrument, .. } = &mut c {
                        *instrument = Some(i);
                    }
                    let _ = app.exec(vec![c]);
                }
            }
        }
        if let Some(r) = changed {
            let mut c = set_channel(id);
            if let Command::SetChannel { instrument, .. } = &mut c {
                *instrument = Some(inst.clone());
            }
            let _ = app.exec_drag(vec![c], &r);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Piano roll").clicked() {
                app.windows.piano_roll = Some(id);
            }
            if ui.button("Eliminar canal").clicked() {
                let _ = app.exec(vec![Command::RemoveChannel { id }]);
            }
        });
    });
    if !open {
        app.windows.instrument = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_grid_aligned_c4_sixteenths_are_steps() {
        let n = Note { channel: 1, start: 48, len: STEP, key: 60, velocity: 0.8 };
        assert!(is_step(&n));
        assert!(!is_step(&Note { key: 62, ..n }));
        assert!(!is_step(&Note { len: 48, ..n }));
        assert!(!is_step(&Note { start: 50, ..n }));
    }
}
