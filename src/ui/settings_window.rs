use super::App;
use crate::audio::Audio;
use eframe::egui::{self, RichText};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let mut open = true;
    let before = app.settings.clone();
    egui::Window::new("Ajustes").open(&mut open).default_width(420.0).show(ctx, |ui| {
        let s = &mut app.settings;
        ui.heading("Apariencia");
        egui::Grid::new("look").num_columns(2).show(ui, |ui| {
            ui.label("Tema");
            ui.horizontal_wrapped(|ui| {
                for (name, acc, bg) in super::theme::THEMES {
                    let on = s.accent == acc && s.background == bg;
                    let b = egui::Button::new(RichText::new(name).color(super::theme::rgb(acc))).fill(super::theme::rgb(bg)).selected(on);
                    if ui.add(b).clicked() {
                        (s.accent, s.background) = (acc, bg);
                    }
                }
            });
            ui.end_row();
            ui.label("Color de acento");
            ui.color_edit_button_srgb(&mut s.accent);
            ui.end_row();
            ui.label("Color de fondo");
            ui.color_edit_button_srgb(&mut s.background);
            ui.end_row();
            ui.label("Escala de la interfaz");
            ui.add(egui::Slider::new(&mut s.ui_scale, 0.6..=2.0));
            ui.end_row();
            ui.label("Tamaño de letra");
            ui.add(egui::Slider::new(&mut s.font_size, 9.0..=20.0));
            ui.end_row();
            ui.label("");
            if ui.button("Restaurar apariencia").clicked() {
                let d = crate::settings::Settings::default();
                (s.accent, s.background, s.ui_scale, s.font_size) = (d.accent, d.background, d.ui_scale, d.font_size);
            }
            ui.end_row();
        });

        ui.separator();
        ui.heading("Audio");
        let mut restart = false;
        egui::Grid::new("audio").num_columns(2).show(ui, |ui| {
            ui.label("Dispositivo");
            let current = s.audio_device.clone().unwrap_or("Predeterminado".into());
            egui::ComboBox::from_id_salt("dev").selected_text(current).width(240.0).show_ui(ui, |ui| {
                if ui.selectable_label(s.audio_device.is_none(), "Predeterminado").clicked() {
                    s.audio_device = None;
                    restart = true;
                }
                for d in Audio::devices() {
                    if ui.selectable_label(s.audio_device.as_ref() == Some(&d), &d).clicked() {
                        s.audio_device = Some(d);
                        restart = true;
                    }
                }
            });
            ui.end_row();
            ui.label("Tamaño de buffer");
            egui::ComboBox::from_id_salt("buf").selected_text(s.buffer_size.to_string()).show_ui(ui, |ui| {
                for b in [128, 256, 512, 1024, 2048] {
                    if ui.selectable_value(&mut s.buffer_size, b, b.to_string()).clicked() {
                        restart = true;
                    }
                }
            });
            ui.end_row();
        });

        ui.separator();
        ui.heading("Proyecto");
        egui::Grid::new("proj").num_columns(2).show(ui, |ui| {
            ui.label("BPM por defecto");
            ui.add(egui::DragValue::new(&mut s.default_bpm).range(20.0..=999.0));
            ui.end_row();
            ui.label("Autoguardado (min, 0 = no)");
            ui.add(egui::DragValue::new(&mut s.autosave_minutes).range(0..=120));
            ui.end_row();
            ui.label("Pasos de deshacer");
            ui.add(egui::DragValue::new(&mut s.undo_limit).range(10..=1000));
            ui.end_row();
        });

        ui.separator();
        ui.heading("Carpetas de samples");
        let mut remove = None;
        for (i, d) in s.sample_dirs.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("×").clicked() {
                    remove = Some(i);
                }
                ui.label(d.display().to_string());
            });
        }
        let mut rescan = false;
        if let Some(i) = remove {
            s.sample_dirs.remove(i);
            rescan = true;
        }
        if ui.button("Añadir carpeta…").clicked() {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                s.sample_dirs.push(d);
                rescan = true;
            }
        }

        ui.separator();
        ui.heading("Exportación y Claude");
        egui::Grid::new("ext").num_columns(2).show(ui, |ui| {
            ui.label("Ruta de ffmpeg");
            let mut t = s.ffmpeg_path.display().to_string();
            if ui.text_edit_singleline(&mut t).changed() {
                s.ffmpeg_path = t.into();
            }
            ui.end_row();
            ui.label("Puerto de conexión");
            ui.add(egui::DragValue::new(&mut s.port).range(1024..=65535));
            ui.end_row();
        });
        ui.label(RichText::new("El puerto se aplica al reiniciar la app.").small().weak());

        if restart {
            app.restart_audio();
        }
        if rescan {
            app.refresh_samples();
        }
    });
    app.windows.settings = open;
    app.history.limit = app.settings.undo_limit;
    if app.settings != before {
        if let Err(e) = app.settings.save() {
            app.notify(format!("No se guardaron los ajustes: {e}"));
        }
    }
}
