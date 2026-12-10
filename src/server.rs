use crate::command::Command;
use crate::export::{analyze_mix, Format};
use crate::project::presets;
use crate::render::PlayMode;
use crate::ui::App;
use eframe::egui;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc;

pub type Reply = mpsc::Sender<Result<Value, String>>;

/// One request from Claude. Wire format: one JSON object per line,
/// `{"id":1,"method":"apply","params":{...}}` → `{"id":1,"result":...}` | `{"id":1,"error":"..."}`.
#[derive(Debug, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Request {
    GetProject { section: Option<String> },
    Apply { commands: Vec<Command> },
    Undo,
    Redo,
    ListSounds,
    Transport { action: String, tick: Option<f64>, mode: Option<PlayMode>, pattern: Option<u32> },
    Export { path: PathBuf, format: Option<Format>, mode: Option<PlayMode> },
    AnalyzeMix { mode: Option<PlayMode> },
    Save { path: Option<PathBuf> },
    Open { path: PathBuf },
    New,
    Screenshot { path: Option<PathBuf> },
    AnalyzeAudio { path: PathBuf },
    ListPlugins,
    OpenPluginWindow { channel: Option<u32>, track: Option<usize>, index: Option<usize> },
    PluginInfo { channel: Option<u32>, track: Option<usize>, index: Option<usize> },
    SeparateStems { path: PathBuf },
    GetSettings,
    SetSettings { settings: Value },
}

impl Request {
    pub fn name(&self) -> &'static str {
        match self {
            Request::GetProject { .. } => "get_project",
            Request::Apply { .. } => "apply",
            Request::Undo => "undo",
            Request::Redo => "redo",
            Request::ListSounds => "list_sounds",
            Request::Transport { .. } => "transport",
            Request::Export { .. } => "export",
            Request::AnalyzeMix { .. } => "analyze_mix",
            Request::Save { .. } => "save",
            Request::Open { .. } => "open",
            Request::New => "new",
            Request::Screenshot { .. } => "screenshot",
            Request::AnalyzeAudio { .. } => "analyze_audio",
            Request::ListPlugins => "list_plugins",
            Request::OpenPluginWindow { .. } => "open_plugin_window",
            Request::PluginInfo { .. } => "plugin_info",
            Request::SeparateStems { .. } => "separate_stems",
            Request::GetSettings => "get_settings",
            Request::SetSettings { .. } => "set_settings",
        }
    }
}

pub struct Pending {
    pub req: Request,
    pub reply: Reply,
}

/// Listens on 127.0.0.1:port; every request is handed to the UI thread through the returned channel.
pub fn spawn(port: u16, ctx: Option<egui::Context>) -> Result<mpsc::Receiver<Pending>, String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|_| format!("Puerto {port} ocupado: Claude no podrá conectar. Cambia el puerto en Ajustes."))?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            std::thread::spawn(move || connection(stream, tx, ctx));
        }
    });
    Ok(rx)
}

fn connection(stream: TcpStream, tx: mpsc::Sender<Pending>, ctx: Option<egui::Context>) {
    let Ok(mut out) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        // Not JSON (e.g. the header of an HTTP request a web page aimed at this port): hang up.
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            let _ = writeln!(out, "{}", json!({ "id": null, "error": "petición inválida: no es JSON" }));
            return;
        };
        let id = v.get("id").cloned().unwrap_or(Value::Null);
        let resp = match serde_json::from_value::<Request>(v) {
            Err(e) => json!({ "id": id, "error": format!("petición inválida: {e}") }),
            Ok(req) => {
                let (rtx, rrx) = mpsc::channel();
                if tx.send(Pending { req, reply: rtx }).is_err() {
                    return;
                }
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
                match rrx.recv() {
                    Ok(Ok(r)) => json!({ "id": id, "result": r }),
                    Ok(Err(e)) => json!({ "id": id, "error": e }),
                    Err(_) => json!({ "id": id, "error": "la app no respondió" }),
                }
            }
        };
        if writeln!(out, "{resp}").is_err() {
            return;
        }
    }
}

const NO_PLUGIN: &str = "no hay un plugin cargado ahí (indica channel, o track e index de un efecto plugin)";

/// Instance id of the plugin a request points at: an instrument channel or a mixer effect.
fn plugin_id(app: &App, channel: Option<u32>, track: Option<usize>, index: Option<usize>) -> Option<u32> {
    match (channel, track, index) {
        (Some(c), _, _) => Some(c),
        (None, Some(t), Some(i)) => match app.project().mixer.get(t).and_then(|m| m.effects.get(i)) {
            Some(crate::project::Effect::Plugin { id, .. }) => Some(*id),
            _ => None,
        },
        _ => None,
    }
}

/// Plugin state blobs are opaque and can be huge: Claude sees only that one exists.
fn hide_plugin_state(v: &mut Value) {
    match v {
        Value::Object(o) => {
            if o.get("type").and_then(Value::as_str) == Some("plugin") {
                o.remove("state");
            }
            o.values_mut().for_each(hide_plugin_state);
        }
        Value::Array(a) => a.iter_mut().for_each(hide_plugin_state),
        _ => {}
    }
}

fn section(app: &App, s: Option<&str>) -> Result<Value, String> {
    let p = app.project();
    let mut full = serde_json::to_value(p).unwrap();
    hide_plugin_state(&mut full);
    let body = match s {
        None | Some("all") => full,
        Some("channels") => json!({ "channels": full["channels"] }),
        Some("patterns") => json!({ "patterns": full["patterns"] }),
        Some("playlist") => json!({ "tracks": full["tracks"], "clips": full["clips"] }),
        Some("mixer") => json!({ "mixer": full["mixer"] }),
        Some("automation") => json!({ "automation": full.get("automation").cloned().unwrap_or(json!([])) }),
        Some(x) => return Err(format!("sección desconocida '{x}' (channels, patterns, playlist, mixer, automation)")),
    };
    Ok(json!({
        "project": body,
        "ui": { "current_pattern": app.current_pattern, "mode": app.mode, "playing": app.playing(), "tick": app.tick(), "file": app.file },
    }))
}

/// Runs a request on the UI thread. `None` = the reply is sent later (worker thread / next frame).
pub fn handle(app: &mut App, req: Request, reply: &Reply) -> Option<Result<Value, String>> {
    Some(match req {
        Request::GetProject { section: s } => section(app, s.as_deref()),
        Request::Apply { commands } => app.exec(commands).map(|ids| {
            let mut r = json!({ "ids": ids, "version": app.history.version });
            if !app.warnings.is_empty() {
                r["warnings"] = json!(std::mem::take(&mut app.warnings));
            }
            r
        }),
        Request::Undo => {
            app.undo();
            Ok(json!({ "version": app.history.version }))
        }
        Request::Redo => {
            app.redo();
            Ok(json!({ "version": app.history.version }))
        }
        Request::ListSounds => Ok({
            app.refresh_samples();
            json!({
            "presets": presets().into_iter().map(|(n, i)| json!({ "name": n, "instrument": i })).collect::<Vec<_>>(),
            "effects": crate::ui::effect_defaults().into_iter().map(|(n, e)| json!({ "name": n, "effect": e })).collect::<Vec<_>>(),
            "samples": app.sample_files,
        })
        }),
        Request::Transport { action, tick, mode, pattern } => {
            if let Some(id) = pattern {
                if app.project().pattern(id).is_none() {
                    return Some(Err(format!("patrón {id} no existe")));
                }
                app.current_pattern = id;
                if mode.is_none() && app.mode != PlayMode::Song {
                    app.set_mode(PlayMode::Pattern { id });
                }
            }
            if let Some(m) = mode {
                app.set_mode(m);
            }
            match action.as_str() {
                "play" => app.play(),
                "stop" => app.stop(),
                "seek" => app.seek(tick.unwrap_or(0.0)),
                "none" => {}
                a => return Some(Err(format!("acción desconocida '{a}' (play, stop, seek, none)"))),
            }
            Ok(json!({ "mode": app.mode, "current_pattern": app.current_pattern }))
        }
        Request::Export { path, format, mode } => {
            let Some(fmt) = format.or_else(|| Format::from_path(&path)) else {
                return Some(Err("formato desconocido: usa .wav, .mp3 o .mp4".into()));
            };
            let mode = mode.unwrap_or_else(|| app.render_mode());
            app.export_bg(path, fmt, mode, Some(reply.clone()));
            return None;
        }
        Request::ListPlugins => {
            app.refresh_plugins();
            Ok(json!({ "plugins": app.plugin_files }))
        }
        Request::OpenPluginWindow { channel, track, index } => match plugin_id(app, channel, track, index) {
            Some(id) => {
                app.open_plugin_editor(id);
                Ok(json!({ "opened": id }))
            }
            None => Err(NO_PLUGIN.into()),
        },
        Request::PluginInfo { channel, track, index } => {
            match plugin_id(app, channel, track, index).and_then(|id| app.plugins.get(id)) {
                Some(pl) => Ok(crate::plugins::describe(&pl.lock().unwrap_or_else(|e| e.into_inner()))),
                None => Err(NO_PLUGIN.into()),
            }
        }
        Request::AnalyzeAudio { path } => {
            let reply = reply.clone();
            std::thread::spawn(move || {
                let _ = reply.send(crate::analysis::analyze_file(&path));
            });
            return None;
        }
        Request::SeparateStems { path } => {
            app.separate_bg(path, Some(reply.clone()));
            return None;
        }
        Request::AnalyzeMix { mode } => {
            let (p, s, mode, reply) = (app.plugins.capture(app.project()), app.samples.clone(), mode.unwrap_or_else(|| app.render_mode()), reply.clone());
            let pl = app.offline_plugins(&p);
            std::thread::spawn(move || {
                let _ = reply.send(Ok(json!({ "mode": mode, "tracks": analyze_mix(&p, s, pl, mode) })));
            });
            return None;
        }
        Request::Save { path } => app.save(path.as_deref()).map(|p| json!({ "path": p })),
        Request::Open { path } => app.open(&path).map(|_| json!({ "ok": true })),
        Request::New => {
            app.new_project();
            Ok(json!({ "ok": true }))
        }
        Request::GetSettings => Ok(json!({ "settings": app.settings, "audio_devices": crate::audio::Audio::devices() })),
        Request::SetSettings { settings } => app.apply_settings(&settings).map(|_| json!({ "settings": app.settings })),
        Request::Screenshot { path } => {
            let path = path.unwrap_or_else(|| std::env::temp_dir().join("estudio-screenshot.png"));
            app.request_screenshot(path, Some(reply.clone()));
            return None;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_json_shapes() {
        let r: Request = serde_json::from_str(r#"{"method":"apply","params":{"commands":[{"op":"set_tempo","bpm":90}]}}"#).unwrap();
        assert!(matches!(r, Request::Apply { ref commands } if commands.len() == 1));
        let r: Request = serde_json::from_str(r#"{"method":"undo"}"#).unwrap();
        assert!(matches!(r, Request::Undo));
        let r: Request = serde_json::from_str(r#"{"method":"transport","params":{"action":"play","mode":{"mode":"song"}}}"#).unwrap();
        assert!(matches!(r, Request::Transport { mode: Some(crate::render::PlayMode::Song), .. }));
        assert_eq!(Request::Undo.name(), "undo");
    }

    #[test]
    fn tcp_roundtrip_and_bad_json() {
        let port = 47911;
        let rx = spawn(port, None).unwrap();
        std::thread::spawn(move || {
            while let Ok(p) = rx.recv() {
                let _ = p.reply.send(Ok(serde_json::json!({ "got": p.req.name() })));
            }
        });
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        use std::io::{BufRead, BufReader, Write};
        writeln!(s, r#"{{"id":7,"method":"undo"}}"#).unwrap();
        writeln!(s, r#"{{"id":8,"method":"nope"}}"#).unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], 7);
        assert_eq!(v["result"]["got"], "undo");
        line.clear();
        r.read_line(&mut line).unwrap();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert!(v["error"].as_str().unwrap().contains("petición inválida"));
    }

    #[test]
    fn non_json_line_closes_connection() {
        // A browser POST to the port: header lines are not JSON, the body would be.
        let port = 47916;
        let rx = spawn(port, None).unwrap();
        std::thread::spawn(move || {
            while let Ok(p) = rx.recv() {
                let _ = p.reply.send(Ok(serde_json::json!({})));
            }
        });
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        use std::io::{BufRead, BufReader, Write};
        write!(s, "POST / HTTP/1.1\r\nHost: x\r\n\r\n{{\"id\":1,\"method\":\"new\"}}\n").unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut all = String::new();
        let mut line = String::new();
        while r.read_line(&mut line).unwrap_or(0) > 0 {
            all.push_str(&line);
            line.clear();
        }
        assert!(!all.contains("\"result\""), "{all}");
    }

    #[test]
    fn port_in_use_is_reported() {
        let _hold = std::net::TcpListener::bind(("127.0.0.1", 47912)).unwrap();
        let e = spawn(47912, None).unwrap_err();
        assert!(e.contains("47912"), "{e}");
    }
}
