use super::{widgets, App};
use crate::command::Command;
use crate::project::{Effect, FilterMode};
use crate::render::Meter;
use eframe::egui::{self, Color32, RichText, Vec2};

fn set_mixer(track: usize) -> Command {
    Command::SetMixer { track, name: None, volume: None, pan: None, mute: None, solo: None }
}

pub fn effect_defaults() -> Vec<(&'static str, Effect)> {
    vec![
        ("EQ", Effect::Eq { low_db: 0.0, mid_db: 0.0, high_db: 0.0 }),
        ("Compresor", Effect::Compressor { threshold_db: -18.0, ratio: 4.0, attack_ms: 10.0, release_ms: 120.0 }),
        ("Reverb", Effect::Reverb { size: 0.6, mix: 0.25 }),
        ("Delay", Effect::Delay { time_beats: 0.75, feedback: 0.35, mix: 0.25 }),
        ("Distorsión", Effect::Distortion { drive: 0.4, mix: 0.6 }),
        ("Filtro", Effect::Filter { mode: FilterMode::LowPass, cutoff: 2000.0, resonance: 0.2 }),
        ("Chorus", Effect::Chorus { rate: 0.8, depth: 0.5, mix: 0.4 }),
        ("Limitador", Effect::Limiter { ceiling_db: -1.0, release_ms: 80.0, gain_db: 0.0 }),
        ("Bitcrusher", Effect::Bitcrusher { bits: 8.0, downsample: 4.0, mix: 0.5 }),
    ]
}

fn effect_name(e: &Effect) -> &'static str {
    match e {
        Effect::Eq { .. } => "EQ",
        Effect::Compressor { .. } => "Compresor",
        Effect::Reverb { .. } => "Reverb",
        Effect::Delay { .. } => "Delay",
        Effect::Distortion { .. } => "Distorsión",
        Effect::Filter { .. } => "Filtro",
        Effect::Chorus { .. } => "Chorus",
        Effect::Limiter { .. } => "Limitador",
        Effect::Bitcrusher { .. } => "Bitcrusher",
        Effect::Plugin { .. } => "Plugin",
    }
}

/// Knobs for one effect. Returns the knob that changed, and whether a discrete control changed.
fn effect_ui(ui: &mut egui::Ui, e: &mut Effect) -> (Option<egui::Response>, bool) {
    let mut changed = None;
    let mut discrete = false;
    let mut k = |ui: &mut egui::Ui, v: &mut f32, r: std::ops::RangeInclusive<f32>, d: f32, l: &str| {
        ui.vertical(|ui| {
            let resp = widgets::knob(ui, v, r, d, l);
            ui.label(RichText::new(l).small());
            if resp.changed() {
                changed = Some(resp);
            }
        });
    };
    ui.horizontal(|ui| match e {
        Effect::Eq { low_db, mid_db, high_db } => {
            k(ui, low_db, -24.0..=24.0, 0.0, "Graves");
            k(ui, mid_db, -24.0..=24.0, 0.0, "Medios");
            k(ui, high_db, -24.0..=24.0, 0.0, "Agudos");
        }
        Effect::Compressor { threshold_db, ratio, attack_ms, release_ms } => {
            k(ui, threshold_db, -60.0..=0.0, -18.0, "Umbral");
            k(ui, ratio, 1.0..=20.0, 4.0, "Ratio");
            k(ui, attack_ms, 0.1..=200.0, 10.0, "Ataque");
            k(ui, release_ms, 5.0..=2000.0, 120.0, "Release");
        }
        Effect::Reverb { size, mix } => {
            k(ui, size, 0.0..=1.0, 0.6, "Tamaño");
            k(ui, mix, 0.0..=1.0, 0.25, "Mezcla");
        }
        Effect::Delay { time_beats, feedback, mix } => {
            k(ui, time_beats, 0.0625..=4.0, 0.75, "Tiempo");
            k(ui, feedback, 0.0..=0.95, 0.35, "Feedback");
            k(ui, mix, 0.0..=1.0, 0.25, "Mezcla");
        }
        Effect::Distortion { drive, mix } => {
            k(ui, drive, 0.0..=1.0, 0.4, "Drive");
            k(ui, mix, 0.0..=1.0, 0.6, "Mezcla");
        }
        Effect::Chorus { rate, depth, mix } => {
            k(ui, rate, 0.05..=10.0, 0.8, "Velocidad");
            k(ui, depth, 0.0..=1.0, 0.5, "Profund.");
            k(ui, mix, 0.0..=1.0, 0.4, "Mezcla");
        }
        Effect::Limiter { ceiling_db, release_ms, gain_db } => {
            k(ui, gain_db, 0.0..=24.0, 0.0, "Ganancia dB");
            k(ui, ceiling_db, -24.0..=0.0, -1.0, "Techo dB");
            k(ui, release_ms, 1.0..=1000.0, 80.0, "Release");
        }
        Effect::Bitcrusher { bits, downsample, mix } => {
            k(ui, bits, 1.0..=16.0, 8.0, "Bits");
            k(ui, downsample, 1.0..=64.0, 4.0, "Reducción");
            k(ui, mix, 0.0..=1.0, 0.5, "Mezcla");
        }
        Effect::Filter { mode, cutoff, resonance } => {
            let before = *mode;
            egui::ComboBox::from_id_salt(ui.next_auto_id()).width(70.0).selected_text(format!("{mode:?}")).show_ui(ui, |ui| {
                ui.selectable_value(mode, FilterMode::LowPass, "LowPass");
                ui.selectable_value(mode, FilterMode::HighPass, "HighPass");
                ui.selectable_value(mode, FilterMode::BandPass, "BandPass");
            });
            k(ui, cutoff, 20.0..=20000.0, 2000.0, "Cutoff");
            k(ui, resonance, 0.0..=1.0, 0.2, "Reso");
            discrete = *mode != before;
        }
        Effect::Plugin { path, .. } => {
            ui.label(path.file_stem().unwrap_or_default().to_string_lossy());
        }
    });
    (changed, discrete)
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut open = true;
    egui::Window::new("Mezclador").id(egui::Id::new("mixer")).open(&mut open).default_pos([240.0, 380.0]).default_width(900.0).show(ctx, |ui| {
        let mixer = app.project().mixer.clone();
        let meters = app.meters.clone();
        ui.horizontal_top(|ui| {
            egui::ScrollArea::horizontal().id_salt("strips").max_width(ui.available_width() - 300.0).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for (i, m) in mixer.iter().enumerate() {
                        let sel = app.mixer_sel == i;
                        let frame = egui::Frame::new()
                            .fill(if sel { Color32::from_gray(70) } else { Color32::from_gray(52) })
                            .corner_radius(3.0)
                            .inner_margin(4.0);
                        let r = frame.show(ui, |ui| {
                            ui.set_width(62.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new(if i == 0 { "Master".to_string() } else { format!("{i}") }).small().weak());
                                ui.label(RichText::new(&m.name).small());
                                let mut pan = m.pan;
                                let r = widgets::knob(ui, &mut pan, -1.0..=1.0, 0.0, "Pan");
                                if r.changed() {
                                    let mut c = set_mixer(i);
                                    if let Command::SetMixer { pan: p, .. } = &mut c {
                                        *p = Some(pan);
                                    }
                                    let _ = app.exec_drag(vec![c], &r);
                                }
                                ui.horizontal(|ui| {
                                    let mt = meters.get(i).copied().unwrap_or(Meter::default());
                                    widgets::meter(ui, &mt, Vec2::new(8.0, 150.0));
                                    let mut vol = m.volume;
                                    let r = widgets::fader(ui, &mut vol, 150.0);
                                    if r.changed() {
                                        let mut c = set_mixer(i);
                                        if let Command::SetMixer { volume, .. } = &mut c {
                                            *volume = Some(vol);
                                        }
                                        let _ = app.exec_drag(vec![c], &r);
                                    }
                                });
                                if i > 0 {
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(m.mute, "M").on_hover_text("Silenciar").clicked() {
                                            let mut c = set_mixer(i);
                                            if let Command::SetMixer { mute, .. } = &mut c {
                                                *mute = Some(!m.mute);
                                            }
                                            let _ = app.exec(vec![c]);
                                        }
                                        if ui.selectable_label(m.solo, "S").on_hover_text("Solo").clicked() {
                                            let mut c = set_mixer(i);
                                            if let Command::SetMixer { solo, .. } = &mut c {
                                                *solo = Some(!m.solo);
                                            }
                                            let _ = app.exec(vec![c]);
                                        }
                                    });
                                }
                                if !m.effects.is_empty() {
                                    ui.label(RichText::new(format!("FX {}", m.effects.len())).small().weak());
                                }
                            });
                        });
                        if r.response.interact(egui::Sense::click()).clicked() {
                            app.mixer_sel = i;
                        }
                    }
                });
            });
            ui.separator();
            // Effect slots of the selected track.
            let t = app.mixer_sel.min(mixer.len() - 1);
            ui.vertical(|ui| {
                ui.set_width(280.0);
                ui.label(RichText::new(format!("Efectos — {}", mixer[t].name)).strong());
                let mut name = mixer[t].name.clone();
                if ui.text_edit_singleline(&mut name).lost_focus() && name != mixer[t].name {
                    let mut c = set_mixer(t);
                    if let Command::SetMixer { name: n, .. } = &mut c {
                        *n = Some(name);
                    }
                    let _ = app.exec(vec![c]);
                }
                for (idx, e) in mixer[t].effects.iter().enumerate() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(effect_name(e)).strong());
                        if let Effect::Plugin { id, .. } = e {
                            if ui.small_button("Abrir").clicked() {
                                app.open_plugin_editor(*id);
                            }
                        }
                        if ui.small_button("×").clicked() {
                            let _ = app.exec(vec![Command::RemoveEffect { track: t, index: idx }]);
                        }
                    });
                    let mut e2 = e.clone();
                    match effect_ui(ui, &mut e2) {
                        (_, true) => {
                            let _ = app.exec(vec![Command::SetEffect { track: t, index: idx, effect: e2 }]);
                        }
                        (Some(r), false) => {
                            let _ = app.exec_drag(vec![Command::SetEffect { track: t, index: idx, effect: e2 }], &r);
                        }
                        _ => {}
                    }
                }
                ui.separator();
                ui.menu_button("+ Añadir efecto", |ui| {
                    for (n, e) in effect_defaults() {
                        if ui.button(n).clicked() {
                            let _ = app.exec(vec![Command::AddEffect { track: t, effect: e }]);
                            ui.close();
                        }
                    }
                    if !app.plugin_files.is_empty() {
                        ui.separator();
                    }
                    for f in app.plugin_files.clone() {
                        if ui.button(f.file_stem().unwrap_or_default().to_string_lossy()).clicked() {
                            let _ = app.exec(vec![Command::AddEffect { track: t, effect: Effect::Plugin { id: 0, path: f, params: Default::default(), state: None } }]);
                            ui.close();
                        }
                    }
                });
            });
        });
    });
    app.windows.mixer = open;
}
