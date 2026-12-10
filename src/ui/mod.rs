mod automation;
mod browser;
mod channel_rack;
mod mixer;
mod piano_roll;
mod playlist;
mod settings_window;
pub mod theme;
mod toolbar;
pub mod widgets;

pub use mixer::effect_defaults;

use crate::audio::{Audio, AudioMsg};
use crate::command::{Command, History};
use crate::dsp::sampler::SampleCache;
use crate::export::{self, Format};
use crate::project::{ClipSource, Instrument, Project};
use crate::render::{Meter, PlayMode};
use crate::settings::{config_dir, Settings};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Windows {
    pub channel_rack: bool,
    /// Channel being edited.
    pub piano_roll: Option<u32>,
    pub mixer: bool,
    pub settings: bool,
    pub automation: bool,
    /// Lane shown in the automation editor.
    pub auto_lane: usize,
    /// Channel whose instrument panel is open.
    pub instrument: Option<u32>,
}

pub struct App {
    pub history: History,
    pub settings: Settings,
    pub audio: Option<Audio>,
    pub samples: Arc<SampleCache>,
    pub file: Option<PathBuf>,
    pub current_pattern: u32,
    pub mode: PlayMode,
    pub windows: Windows,
    pub claude_activity: Option<(String, Instant)>,
    pub toast: Option<(String, Instant)>,
    pub meters: Vec<Meter>,
    pub sample_files: Vec<PathBuf>,
    pub last_sent_version: u64,
    /// Piano roll: snap in ticks and length of the last drawn note.
    pub pr_snap: u32,
    pub pr_len: u32,
    pr_drag: Option<piano_roll::Drag>,
    pr_scrolled_for: Option<u32>,
    /// Playlist zoom, pixels per beat.
    pub pl_zoom: f32,
    pub mixer_sel: usize,
    applied_settings: Option<Settings>,
    last_autosave: Instant,
    jobs_tx: mpsc::Sender<String>,
    jobs_rx: mpsc::Receiver<String>,
    /// Pending screenshot: where to save it, and who to tell.
    shot: Option<(PathBuf, Option<mpsc::Sender<Result<serde_json::Value, String>>>)>,
    frames: u64,
    requests: Option<mpsc::Receiver<crate::server::Pending>>,
    /// Problems Claude should hear about with its next `apply` (e.g. samples that failed to load).
    pub warnings: Vec<String>,
    pub plugins: crate::plugins::PluginPool,
    pub plugin_files: Vec<PathBuf>,
    plugin_windows: Vec<vst3_host::PluginWindow>,
    /// Plugin instances lent to export/analysis threads; dropped here, on the UI thread, once they are done.
    offline_plugins: Vec<(crate::plugins::PluginPool, crate::plugins::Instances)>,
    /// Offer to install this exe (it was run from a download, not from the installed copy).
    install_offer: bool,
    failed_samples: std::collections::HashSet<PathBuf>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, open: Option<PathBuf>) -> Self {
        let settings = Settings::load();
        let mut project = Project::new_default();
        project.tempo = settings.default_bpm;
        let (jobs_tx, jobs_rx) = mpsc::channel();
        let mut app = App {
            current_pattern: project.patterns[0].id,
            history: History::new(project, settings.undo_limit),
            audio: None,
            samples: Arc::default(),
            file: None,
            mode: PlayMode::Song,
            windows: Windows { channel_rack: true, ..Default::default() },
            claude_activity: None,
            toast: None,
            meters: vec![],
            sample_files: vec![],
            last_sent_version: u64::MAX,
            pr_snap: crate::project::STEP,
            pr_len: crate::project::STEP,
            pr_drag: None,
            pr_scrolled_for: None,
            pl_zoom: 24.0,
            mixer_sel: 1,
            applied_settings: None,
            last_autosave: Instant::now(),
            jobs_tx,
            jobs_rx,
            shot: std::env::var_os("ESTUDIO_SHOT").map(|p| (PathBuf::from(p), None)),
            frames: 0,
            requests: None,
            warnings: vec![],
            plugins: Default::default(),
            plugin_files: vec![],
            plugin_windows: vec![],
            offline_plugins: vec![],
            install_offer: crate::install::should_offer(),
            failed_samples: Default::default(),
            settings,
        };
        app.mode = PlayMode::Pattern { id: app.current_pattern };
        app.restart_audio();
        app.refresh_samples();
        match crate::server::spawn(app.settings.port, Some(cc.egui_ctx.clone())) {
            Ok(rx) => app.requests = Some(rx),
            Err(e) => app.notify(e),
        }
        if let Some(path) = open {
            if let Err(e) = app.open(&path) {
                app.notify(e);
            }
        } else if let Ok(p) = std::fs::read_to_string(crate::folder::stash_path(None)).map_err(|e| e.to_string()).and_then(|s| parse_project(&s)) {
            app.load_project(p, None);
            app.notify("Recuperado el último proyecto sin guardar");
        }
        app.sync();
        app
    }

    pub fn project(&self) -> &Project {
        &self.history.project
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn restart_audio(&mut self) {
        self.audio = None;
        match Audio::start(&self.settings) {
            Ok(a) => self.audio = Some(a),
            Err(e) => self.notify(format!("Audio: {e}")),
        }
        self.last_sent_version = u64::MAX;
        self.sync();
        self.send(AudioMsg::Mode(self.mode));
    }

    fn send(&self, m: AudioMsg) {
        if let Some(a) = &self.audio {
            let _ = a.tx.send(m);
        }
    }

    /// The ONLY way the UI changes the project.
    pub fn exec(&mut self, cmds: Vec<Command>) -> Result<Vec<Option<u32>>, String> {
        let r = self.history.apply_batch(cmds);
        self.after(r)
    }

    /// For continuous gestures: the first change of a drag opens an undo step, the rest fold into it.
    pub fn exec_drag(&mut self, cmds: Vec<Command>, resp: &egui::Response) -> Result<Vec<Option<u32>>, String> {
        let r = if resp.dragged() && !resp.drag_started() { self.history.apply_merge(cmds) } else { self.history.apply_batch(cmds) };
        self.after(r)
    }

    fn after(&mut self, r: Result<Vec<Option<u32>>, String>) -> Result<Vec<Option<u32>>, String> {
        match &r {
            Ok(_) => {
                self.fix_selection();
                self.sync()
            }
            Err(e) => self.notify(e.clone()),
        }
        r
    }

    pub fn undo(&mut self) {
        if self.history.undo() {
            self.fix_selection();
            self.sync();
        }
    }

    pub fn redo(&mut self) {
        if self.history.redo() {
            self.fix_selection();
            self.sync();
        }
    }

    fn fix_selection(&mut self) {
        if self.project().pattern(self.current_pattern).is_none() {
            if let Some(p) = self.project().patterns.first() {
                self.current_pattern = p.id;
            }
        }
        if let PlayMode::Pattern { .. } = self.mode {
            self.set_mode(PlayMode::Pattern { id: self.current_pattern });
        }
    }

    /// Pushes the current project (and any newly referenced samples) to the audio thread.
    pub fn sync(&mut self) {
        if self.history.version == self.last_sent_version {
            return;
        }
        self.last_sent_version = self.history.version;
        let p = &self.history.project;
        let paths: Vec<PathBuf> = p
            .channels
            .iter()
            .filter_map(|c| match &c.instrument {
                Instrument::Sampler { path, .. } => Some(path.clone()),
                _ => None,
            })
            .chain(p.clips.iter().filter_map(|c| match &c.source {
                ClipSource::Audio { path, .. } => Some(path.clone()),
                _ => None,
            }))
            .filter(|path| self.samples.get(path).is_none() && !self.failed_samples.contains(path))
            .collect();
        let mut errors = vec![];
        if !paths.is_empty() {
            let cache = Arc::make_mut(&mut self.samples);
            for path in paths {
                if let Err(e) = cache.ensure(&path) {
                    errors.push(e);
                    self.failed_samples.insert(path);
                }
            }
        }
        if let Some(e) = errors.last() {
            self.notify(e.clone());
        }
        self.warnings.extend(errors);
        let sr = self.audio.as_ref().map_or(44100, |a| a.sample_rate) as f64;
        let perr = self.plugins.sync(&self.history.project, sr);
        if let Some(e) = perr.last() {
            self.notify(e.clone());
        }
        self.warnings.extend(perr);
        self.send(AudioMsg::Plugins(self.plugins.instances()));
        self.send(AudioMsg::Project(Arc::new(self.history.project.clone()), self.samples.clone()));
    }

    pub fn set_mode(&mut self, m: PlayMode) {
        self.mode = m;
        self.send(AudioMsg::Mode(m));
    }

    pub fn playing(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| a.status.playing())
    }

    pub fn tick(&self) -> f64 {
        self.audio.as_ref().map_or(0.0, |a| a.status.tick())
    }

    pub fn play(&mut self) {
        self.send(AudioMsg::Mode(self.mode));
        self.send(AudioMsg::Play);
    }

    pub fn stop(&mut self) {
        self.send(AudioMsg::Stop);
        self.send(AudioMsg::Seek(0.0));
    }

    pub fn seek(&mut self, tick: f64) {
        self.send(AudioMsg::Seek(tick));
    }

    /// Stops where it is (■ rewinds; this does not).
    pub fn pause(&mut self) {
        self.send(AudioMsg::Stop);
    }

    pub fn toggle_play(&mut self) {
        if self.playing() { self.pause() } else { self.play() }
    }

    pub fn new_project(&mut self) {
        let mut p = Project::new_default();
        p.tempo = self.settings.default_bpm;
        self.load_project(p, None);
    }

    fn load_project(&mut self, p: Project, file: Option<PathBuf>) {
        if let Err(e) = self.stash() {
            self.notify(e);
        }
        self.stop();
        self.current_pattern = p.patterns.first().map_or(0, |p| p.id);
        self.history.replace(p);
        self.file = file;
        self.windows.piano_roll = None;
        self.windows.instrument = None;
        self.set_mode(PlayMode::Pattern { id: self.current_pattern });
        self.sync();
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let s = std::fs::read_to_string(path).map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))?;
        let p = parse_project(&s)?;
        self.load_project(p, Some(path.to_path_buf()));
        self.refresh_samples();
        Ok(())
    }

    /// Saves to `path`, or the current file. Returns where it went.
    pub fn save(&mut self, path: Option<&Path>) -> Result<PathBuf, String> {
        let path = path.map(Path::to_path_buf).or_else(|| self.file.clone()).ok_or("sin ruta para guardar")?;
        let path = if path.extension().is_none() { path.with_extension("estudio") } else { path };
        let s = serde_json::to_string_pretty(&self.plugins.capture(self.project())).unwrap();
        std::fs::write(&path, s).map_err(|e| format!("no se pudo guardar {}: {e}", path.display()))?;
        self.file = Some(path.clone());
        Ok(path)
    }

    pub fn save_dialog(&mut self, force_dialog: bool) {
        let path = if force_dialog || self.file.is_none() {
            match rfd::FileDialog::new().add_filter("Proyecto Estudio", &["estudio"]).save_file() {
                Some(p) => Some(p),
                None => return,
            }
        } else {
            None
        };
        match self.save(path.as_deref()) {
            Ok(p) => self.notify(format!("Guardado en {}", p.display())),
            Err(e) => self.notify(e),
        }
    }

    pub fn open_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Proyecto Estudio", &["estudio"]).pick_file() {
            if let Err(e) = self.open(&p) {
                self.notify(e);
            }
        }
    }

    /// Mode for export/analysis: the song if it has clips, else the current pattern.
    pub fn render_mode(&self) -> PlayMode {
        if self.project().clips.is_empty() { PlayMode::Pattern { id: self.current_pattern } } else { PlayMode::Song }
    }

    pub fn export_dialog(&mut self, fmt: Format) {
        let ext = match fmt {
            Format::Wav => "wav",
            Format::Mp3 => "mp3",
            Format::Mp4 => "mp4",
        };
        let mut dlg = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("beat.{ext}"));
        if let Some(dir) = self.file.as_deref().and_then(Path::parent).map(|d| d.join("exports")).filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(path) = dlg.save_file() {
            self.export_bg(path, fmt, self.render_mode(), None);
        }
    }

    /// Exports on a worker thread; `reply` (if any) receives the result too.
    pub fn export_bg(&mut self, path: PathBuf, fmt: Format, mode: PlayMode, reply: Option<mpsc::Sender<Result<serde_json::Value, String>>>) {
        let (p, s, ff, tx) = (self.plugins.capture(self.project()), self.samples.clone(), self.settings.ffmpeg_path.clone(), self.jobs_tx.clone());
        let pl = self.offline_plugins(&p);
        self.notify("Exportando…");
        std::thread::spawn(move || {
            let r = export::export(&p, s, pl, mode, &path, fmt, &ff);
            let _ = tx.send(match &r {
                Ok(()) => format!("Exportado: {}", path.display()),
                Err(e) => e.clone(),
            });
            if let Some(reply) = reply {
                let _ = reply.send(r.map(|_| serde_json::json!({ "path": path })));
            }
        });
    }

    /// Keeps edited work before it is replaced or the app closes: in its file, or the autosave if untitled.
    fn stash(&mut self) -> Result<(), String> {
        if !self.history.dirty() {
            return Ok(());
        }
        let path = crate::folder::stash_path(self.file.as_deref());
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(&path, serde_json::to_string_pretty(&self.plugins.capture(self.project())).unwrap()).map_err(|e| format!("no se pudo guardar {}: {e}", path.display()))
    }

    /// Applies a partial settings change (from Claude) as the settings window would.
    pub fn apply_settings(&mut self, patch: &serde_json::Value) -> Result<(), String> {
        let new = self.settings.patched(patch)?;
        let audio = new.audio_device != self.settings.audio_device || new.buffer_size != self.settings.buffer_size;
        let samples = new.sample_dirs != self.settings.sample_dirs;
        self.settings = new;
        self.history.limit = self.settings.undo_limit;
        self.settings.save()?;
        if audio {
            self.restart_audio();
        }
        if samples {
            self.refresh_samples();
        }
        Ok(())
    }

    pub fn analyze_bg(&mut self, path: PathBuf) {
        let tx = self.jobs_tx.clone();
        self.notify("Analizando…");
        std::thread::spawn(move || {
            let _ = tx.send(match crate::analysis::analyze_file(&path) {
                Ok(v) => format!("{}: {} BPM · {}", path.file_name().unwrap_or_default().to_string_lossy(), v["bpm"], v["key"]["name"].as_str().unwrap_or("?")),
                Err(e) => e,
            });
        });
    }

    /// Copies a song into the project's samples/ (or just lists it, for an untitled project).
    pub fn import_dialog(&mut self) {
        let Some(src) = rfd::FileDialog::new().add_filter("Audio", &["wav", "mp3", "flac", "ogg", "aif", "aiff"]).pick_file() else { return };
        let Some(dir) = self.file.as_deref().map(crate::folder::samples_dir) else {
            self.settings.sample_dirs.push(src.parent().unwrap_or(Path::new(".")).to_path_buf());
            let _ = self.settings.save();
            return self.refresh_samples();
        };
        let dest = dir.join(src.file_name().unwrap_or_default());
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&src, &dest)) {
            Ok(_) => {
                self.notify(format!("Importado: {}", dest.display()));
                self.refresh_samples();
            }
            Err(e) => self.notify(format!("no se pudo importar: {e}")),
        }
    }

    /// Separates `song` into stems on a worker thread (into the project's samples/, or next to the song).
    pub fn separate_bg(&mut self, song: PathBuf, reply: Option<mpsc::Sender<Result<serde_json::Value, String>>>) {
        let samples = self.file.as_deref().map(crate::folder::samples_dir).unwrap_or_else(|| song.with_extension("").with_file_name("samples"));
        let tx = self.jobs_tx.clone();
        self.notify("Separando pistas… (la primera vez instala Demucs y tarda unos minutos)");
        std::thread::spawn(move || {
            let r = crate::stems::separate(&song, &samples);
            let _ = tx.send(match &r {
                Ok(_) => format!("Pistas separadas en {}", samples.join("stems").display()),
                Err(e) => e.clone(),
            });
            let _ = tx.send(REFRESH.into());
            if let Some(reply) = reply {
                let _ = reply.send(r.map(|v| serde_json::json!(crate::stems::STEMS.iter().zip(v).collect::<std::collections::BTreeMap<_, _>>())));
            }
        });
    }

    fn install_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Instalar Claude Studio").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label("Instala la app en tu usuario para abrirla desde cualquier terminal con  estudio  y conectarla con Claude Code.");
            ui.label(format!("Se copia a {} y se añade a tu PATH. No necesita permisos de administrador.", crate::install::dir().display()));
            ui.horizontal(|ui| {
                if ui.button("Instalar").clicked() {
                    match crate::install::install() {
                        Ok(_) => self.notify("Instalado. Abre una terminal nueva y escribe:  estudio nuevo mi-beat"),
                        Err(e) => self.notify(e),
                    }
                    self.install_offer = false;
                }
                if ui.button("Ahora no").clicked() {
                    self.install_offer = false;
                }
            });
        });
    }

    /// Fresh plugin instances for an offline render of `p`. Created here because plugins must be
    /// created and destroyed on the UI thread (JUCE plugins crash otherwise); the worker only processes.
    pub fn offline_plugins(&mut self, p: &Project) -> crate::plugins::Instances {
        let mut pool = crate::plugins::PluginPool::default();
        pool.sync(p, export::EXPORT_SR as f64);
        let inst = pool.instances();
        self.offline_plugins.push((pool, inst.clone()));
        inst
    }

    /// Opens the plugin's own window (instrument: channel id; effect: its `id`).
    pub fn open_plugin_editor(&mut self, id: u32) {
        let Some(pl) = self.plugins.get(id).cloned() else {
            return self.notify("el plugin no está cargado");
        };
        let mut w = vst3_host::PluginWindow::new(pl);
        match w.open() {
            Ok(()) => self.plugin_windows.push(w),
            Err(e) => self.notify(format!("el plugin no tiene ventana: {e}")),
        }
    }

    /// .vst3 plugins in the project's plugins/, the settings' folders and the system VST3 folder.
    pub fn refresh_plugins(&mut self) {
        let mut dirs: Vec<PathBuf> = self.file.as_deref().and_then(Path::parent).map(|d| d.join("plugins")).into_iter().collect();
        dirs.extend(self.settings.plugin_dirs.iter().cloned());
        self.plugin_files = crate::plugins::scan(&dirs);
        self.plugins.clear_failed();
    }

    pub fn refresh_samples(&mut self) {
        self.failed_samples.clear();
        self.refresh_plugins();
        fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && depth < 6 {
                    walk(&p, out, depth + 1);
                } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| ["wav", "mp3", "flac", "ogg", "aif", "aiff"].contains(&x.to_ascii_lowercase().as_str())) {
                    out.push(p);
                }
            }
        }
        let mut v = vec![];
        let project_samples = self.file.as_deref().map(crate::folder::samples_dir);
        for d in project_samples.iter().chain(&self.settings.sample_dirs) {
            walk(d, &mut v, 0);
        }
        v.sort();
        self.sample_files = v;
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.wants_keyboard_input() {
            return;
        }
        let (space, undo, redo, redo2, save, f5, f6, f7, f9) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Space),
                i.consume_key(Modifiers::COMMAND, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::Y),
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z),
                i.consume_key(Modifiers::COMMAND, Key::S),
                i.consume_key(Modifiers::NONE, Key::F5),
                i.consume_key(Modifiers::NONE, Key::F6),
                i.consume_key(Modifiers::NONE, Key::F7),
                i.consume_key(Modifiers::NONE, Key::F9),
            )
        });
        if space {
            self.toggle_play();
        }
        if undo {
            self.undo();
        }
        if redo || redo2 {
            self.redo();
        }
        if save {
            self.save_dialog(false);
        }
        if f5 {
            self.set_mode(PlayMode::Song);
        }
        if f6 {
            self.windows.channel_rack = !self.windows.channel_rack;
        }
        if f7 {
            self.windows.piano_roll = match self.windows.piano_roll {
                Some(_) => None,
                None => self.project().channels.first().map(|c| c.id),
            };
        }
        if f9 {
            self.windows.mixer = !self.windows.mixer;
        }
    }

    fn autosave(&mut self) {
        let mins = self.settings.autosave_minutes;
        if mins == 0 || self.last_autosave.elapsed() < Duration::from_secs(mins as u64 * 60) {
            return;
        }
        self.last_autosave = Instant::now();
        if self.file.is_some() {
            if let Err(e) = self.save(None) {
                self.notify(e);
            }
            return;
        }
        let path = config_dir().join("autosave.estudio");
        let _ = std::fs::create_dir_all(config_dir());
        let _ = std::fs::write(path, serde_json::to_string(self.project()).unwrap());
    }
}

impl App {
    fn pump_requests(&mut self) {
        let Some(rx) = self.requests.take() else { return };
        while let Ok(p) = rx.try_recv() {
            self.claude_activity = Some((p.req.name().to_string(), Instant::now()));
            if let Some(r) = crate::server::handle(self, p.req, &p.reply) {
                let _ = p.reply.send(r);
            }
        }
        self.requests = Some(rx);
    }
}

/// Job message asking the UI to rescan samples (new stems appeared).
const REFRESH: &str = "\u{0}refresh";

fn parse_project(s: &str) -> Result<Project, String> {
    let p: Project = serde_json::from_str(s).map_err(|e| format!("proyecto inválido: {e}"))?;
    crate::command::validate(&p).map_err(|e| format!("proyecto inválido: {e}"))?;
    Ok(p)
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.stash();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump_requests();
        if self.applied_settings.as_ref() != Some(&self.settings) {
            theme::apply(ctx, &self.settings);
            self.applied_settings = Some(self.settings.clone());
        }
        while let Ok(msg) = self.jobs_rx.try_recv() {
            if msg == REFRESH {
                self.refresh_samples();
            } else {
                self.notify(msg);
            }
        }
        if let Some(a) = &self.audio {
            let m = a.status.take_meters();
            if !m.is_empty() {
                self.meters = m;
            }
        }
        self.plugin_windows.retain(|w| w.is_open() && !w.closed_by_user());
        self.offline_plugins.retain(|(_, inst)| Arc::strong_count(inst) > 1);
        self.plugins.collect();
        self.shortcuts(ctx);
        self.autosave();

        toolbar::show(self, ctx);
        browser::show(self, ctx);
        egui::CentralPanel::default().show(ctx, |ui| playlist::show(self, ui));
        if self.windows.channel_rack {
            channel_rack::show(self, ctx);
        }
        channel_rack::instrument_window(self, ctx);
        if self.windows.piano_roll.is_some() {
            piano_roll::show(self, ctx);
        }
        if self.windows.mixer {
            mixer::show(self, ctx);
        }
        if self.install_offer {
            self.install_window(ctx);
        }
        if self.windows.automation {
            automation::show(self, ctx);
        }
        if self.windows.settings {
            settings_window::show(self, ctx);
        }
        if let Some((msg, t)) = &self.toast {
            if t.elapsed() < Duration::from_secs(5) {
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::RIGHT_BOTTOM, [-12.0, -12.0]).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| ui.add(egui::Label::new(msg.as_str()).extend()));
                });
            } else {
                self.toast = None;
            }
        }
        self.frames += 1;
        self.handle_screenshot(ctx);
        // Keep meters and playhead moving.
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

impl App {
    /// Asks for a screenshot of the window, saved as PNG to `path`.
    pub fn request_screenshot(&mut self, path: PathBuf, reply: Option<mpsc::Sender<Result<serde_json::Value, String>>>) {
        self.shot = Some((path, reply));
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let Some((path, reply)) = self.shot.take() else { return };
            let r = save_png(&path, &img).map(|_| serde_json::json!({ "path": path }));
            if let Some(tx) = reply {
                let _ = tx.send(r);
            } else if std::env::var_os("ESTUDIO_SHOT").is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if self.shot.is_some() && self.frames > 30 && self.frames % 10 == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
    }
}

fn save_png(path: &Path, img: &egui::ColorImage) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(img.as_raw()).map_err(|e| e.to_string())
}

pub fn run(open: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1400.0, 850.0]).with_min_inner_size([900.0, 560.0]).with_title("Estudio").with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon64.png")).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("Estudio", options, Box::new(move |cc| Ok(Box::new(App::new(cc, open)))))
}
