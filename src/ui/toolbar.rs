use super::{widgets, App};
use crate::command::Command;
use crate::export::Format;
use crate::render::{Meter, PlayMode};
use eframe::egui::{self, RichText};
use std::time::Duration;

pub fn show(app: &mut App, ctx: &egui::Context) {
    egui::TopBottomPanel::top("toolbar").exact_height(38.0).show(ctx, |ui| {
        ui.horizontal_centered(|ui| {
            ui.menu_button("Archivo", |ui| {
                if ui.button("Nuevo").clicked() {
                    app.new_project();
                    ui.close();
                }
                if ui.button("Abrir…").clicked() {
                    ui.close();
                    app.open_dialog();
                }
                if ui.button("Guardar   Ctrl+S").clicked() {
                    ui.close();
                    app.save_dialog(false);
                }
                if ui.button("Guardar como…").clicked() {
                    ui.close();
                    app.save_dialog(true);
                }
                ui.separator();
                for (label, f) in [("Exportar WAV…", Format::Wav), ("Exportar MP3…", Format::Mp3), ("Exportar MP4…", Format::Mp4)] {
                    if ui.button(label).clicked() {
                        ui.close();
                        app.export_dialog(f);
                    }
                }
            });
            ui.menu_button("Editar", |ui| {
                if ui.button("Deshacer   Ctrl+Z").clicked() {
                    app.undo();
                }
                if ui.button("Rehacer   Ctrl+Y").clicked() {
                    app.redo();
                }
            });
            ui.menu_button("Ver", |ui| {
                ui.checkbox(&mut app.windows.channel_rack, "Channel rack   F6");
                ui.checkbox(&mut app.windows.mixer, "Mezclador   F9");
                ui.checkbox(&mut app.windows.automation, "Automatización");
                if ui.button("Piano roll   F7").clicked() {
                    app.windows.piano_roll = app.project().channels.first().map(|c| c.id);
                }
            });
            if ui.button("Ajustes").clicked() {
                app.windows.settings = !app.windows.settings;
            }
            ui.separator();

            let song = app.mode == PlayMode::Song;
            if ui.selectable_label(!song, "PAT").on_hover_text("Reproducir el patrón").clicked() {
                app.set_mode(PlayMode::Pattern { id: app.current_pattern });
            }
            if ui.selectable_label(song, "SONG").on_hover_text("Reproducir la playlist (F5)").clicked() {
                app.set_mode(PlayMode::Song);
            }
            let playing = app.playing();
            if ui.button(RichText::new(if playing { "⏸" } else { "▶" }).size(18.0)).on_hover_text("Espacio").clicked() {
                app.toggle_play();
            }
            if ui.button(RichText::new("■").size(16.0)).clicked() {
                app.stop();
            }

            let mut bpm = app.project().tempo;
            let r = ui.add(egui::DragValue::new(&mut bpm).range(20.0..=999.0).speed(0.5).fixed_decimals(1).suffix(" BPM"));
            if r.changed() {
                let _ = app.exec_drag(vec![Command::SetTempo { bpm }], &r);
            }

            let tick = app.tick();
            let beat = tick / crate::project::PPQ as f64;
            let bpb = app.project().beats_per_bar as f64;
            ui.label(RichText::new(format!("{}:{}", (beat / bpb) as u32 + 1, (beat % bpb) as u32 + 1)).monospace().size(15.0));

            ui.separator();
            let name = app.project().pattern(app.current_pattern).map_or("—".to_string(), |p| p.name.clone());
            egui::ComboBox::from_id_salt("pattern").selected_text(name).show_ui(ui, |ui| {
                let pats: Vec<(u32, String)> = app.project().patterns.iter().map(|p| (p.id, p.name.clone())).collect();
                for (id, n) in pats {
                    if ui.selectable_label(id == app.current_pattern, n).clicked() {
                        app.current_pattern = id;
                        if app.mode != PlayMode::Song {
                            app.set_mode(PlayMode::Pattern { id });
                        }
                    }
                }
            });
            if ui.button("+").on_hover_text("Nuevo patrón").clicked() {
                let n = app.project().patterns.len() + 1;
                if let Ok(ids) = app.exec(vec![Command::AddPattern { name: format!("Patrón {n}"), length_steps: 16 }]) {
                    if let Some(Some(id)) = ids.first() {
                        app.current_pattern = *id;
                        if app.mode != PlayMode::Song {
                            app.set_mode(PlayMode::Pattern { id: *id });
                        }
                    }
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let m = app.meters.first().copied().unwrap_or(Meter::default());
                widgets::meter(ui, &m, egui::vec2(90.0, 10.0));
                ui.label("Master");
                ui.separator();
                let accent = super::theme::accent(ctx);
                match &app.claude_activity {
                    Some((what, t)) if t.elapsed() < Duration::from_secs(3) => {
                        ui.label(RichText::new(format!("Claude: {what}")).color(accent));
                    }
                    _ => {
                        ui.label(RichText::new("Claude").weak());
                    }
                }
                if let Some(f) = &app.file {
                    ui.label(RichText::new(f.file_name().unwrap_or_default().to_string_lossy()).weak());
                }
            });
        });
    });
}
