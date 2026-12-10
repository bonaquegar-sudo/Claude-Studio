use super::App;
use crate::command::Command;
use crate::project::{presets, Instrument};
use eframe::egui::{self, RichText};

pub fn show(app: &mut App, ctx: &egui::Context) {
    egui::SidePanel::left("browser").default_width(190.0).resizable(true).show(ctx, |ui| {
        ui.add_space(4.0);
        ui.label(RichText::new("NAVEGADOR").small().weak());
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::CollapsingHeader::new("Instrumentos").default_open(true).show(ui, |ui| {
                for (name, inst) in presets() {
                    if ui.selectable_label(false, name).on_hover_text("Clic: añadir al channel rack").clicked() {
                        add_channel(app, name.to_string(), inst);
                    }
                }
            });
            egui::CollapsingHeader::new("Plugins VST3").default_open(true).show(ui, |ui| {
                if app.plugin_files.is_empty() {
                    ui.label(RichText::new("Pon plugins .vst3 en plugins/ del proyecto").weak());
                }
                for f in app.plugin_files.clone() {
                    let name = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
                    if ui.selectable_label(false, &name).on_hover_text(format!("{}\nClic: añadir como instrumento · Efectos: desde el mezclador", f.display())).clicked() {
                        add_channel(app, name, Instrument::Plugin { path: f, params: Default::default(), state: None });
                    }
                }
            });
            egui::CollapsingHeader::new("Samples").default_open(true).show(ui, |ui| {
                if app.settings.sample_dirs.is_empty() {
                    ui.label(RichText::new("Añade carpetas en Ajustes").weak());
                }
                ui.horizontal(|ui| {
                    if ui.small_button("↻ Actualizar").clicked() {
                        app.refresh_samples();
                    }
                    if ui.small_button("+ Importar canción").on_hover_text("Copia un audio a samples/ del proyecto").clicked() {
                        app.import_dialog();
                    }
                });
                let files = app.sample_files.clone();
                for f in files {
                    let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let r = ui.selectable_label(false, &name).on_hover_text(format!("{}\nClic: añadir como canal · Arrastrar: a la playlist · Clic derecho: analizar o separar", f.display()));
                    if r.clicked() {
                        add_channel(app, name.rsplit_once('.').map_or(name.clone(), |x| x.0.to_string()), Instrument::Sampler { path: f.clone(), root_key: 60 });
                    }
                    r.context_menu(|ui| {
                        if ui.button("Analizar BPM y tonalidad").clicked() {
                            app.analyze_bg(f.clone());
                            ui.close();
                        }
                        if ui.button("Separar pistas (IA)").clicked() {
                            app.separate_bg(f.clone(), None);
                            ui.close();
                        }
                    });
                    r.dnd_set_drag_payload(f);
                }
            });
        });
    });
}

fn add_channel(app: &mut App, name: String, instrument: Instrument) {
    // Route new channels to the first mixer insert nobody uses yet.
    let used: Vec<usize> = app.project().channels.iter().map(|c| c.mixer_track).collect();
    let free = (1..app.project().mixer.len()).find(|t| !used.contains(t));
    let _ = app.exec(vec![Command::AddChannel { name, instrument, mixer_track: free }]);
    app.windows.channel_rack = true;
}
