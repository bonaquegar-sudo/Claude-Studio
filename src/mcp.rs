//! `estudio mcp`: stdio MCP server (JSON-RPC 2.0) that forwards tool calls to the running app over TCP.
use crate::settings::Settings;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

const PROTOCOL: &str = "2025-06-18";

const INSTRUCTIONS: &str = "Estudio es un DAW estilo FL Studio que controlas por completo con estas herramientas; el usuario ve cada cambio en directo y puede deshacerlo con Ctrl+Z. \
Trabaja como un productor profesional con criterio propio: decide tú la paleta, el groove, el arreglo y la mezcla, usa sonidos reales (librerías .sfz y plugins VST3 gratuitos que descargas a la carpeta de la canción) y explica tus decisiones. El método completo está en el skill estudio-beats. \
Flujo: get_project → apply (lotes de órdenes; cada lote es un paso de deshacer) → transport play → analyze_mix para revisar niveles → export. \
Para remezclar una canción: analyze_audio (BPM, tonalidad) y separate_stems (voz, batería, bajo, resto); la receta está en el skill estudio-beats. Usa screenshot para ver la interfaz y get_settings/set_settings para los ajustes. new_project y open_project no se deshacen con Ctrl+Z: el proyecto anterior se guarda antes. Tiempo en ticks: 96 por negra, 24 por paso de 1/16. Nota 60 = C4.";

const APPLY_DOC: &str = r#"Aplica un lote de órdenes al proyecto (todas o ninguna; un paso de deshacer). Devuelve los ids creados en orden.
Unidades: tiempo en ticks (PPQ 96; 1 paso 1/16 = 24 ticks; 1 compás 4/4 = 384). key MIDI 0..127 (60 = C4). volume lineal 0..2 (0.8 por defecto). pan -1..1. velocity 0..1.
Órdenes (campo "op"):
- set_tempo {bpm 20..999} · set_swing {amount 0..1}
- add_channel {name, instrument, mixer_track?} → id. instrument: {"type":"synth", osc1, osc2 (sine|saw|square|triangle|noise), osc2_detune (semitonos), osc_mix 0..1, attack, decay, release (s), sustain 0..1, cutoff Hz, resonance 0..1, glide} | {"type":"drum","kind":"kick|snare|clap|hat_closed|hat_open|bass808","tune":1,"decay":1} | {"type":"sampler","path":"C:/...wav","root_key":60} (root_key opcional, 60 por defecto; un archivo suena a su tono en root_key y en estéreo si el archivo es estéreo; un .sfz es un instrumento multisample que toca la nota real con sus capas de velocidad y release) | {"type":"plugin","path":"C:/.../Synth.vst3"} (instrumento VST3 externo; ver list_plugins y plugin_info). Los drums suenan a su tono con key 60 (bass808 usa la nota real: tócalo con add_notes en keys 24..48. Es mono: suena lo que dure la nota y si una nota empieza antes de que acabe la anterior hace slide hasta ella; un synth con glide > 0 hace lo mismo).
- remove_channel {id} · set_channel {id, name?, instrument?, volume?, pan?, mute?, mixer_track?}
- add_pattern {name, length_steps} → id · remove_pattern {id} · set_pattern {id, name?, length_steps?}
- toggle_step {pattern, channel, step} (paso del channel rack: nota key 60, 1/16)
- add_notes {pattern, notes:[{channel, start, len, key, velocity}]} · remove_notes {pattern, channel?, from, to, key?} (borra notas con start en [from,to))
- add_clip {track 0..7, start, len?, source:{"type":"pattern","pattern":id} | {"type":"audio","path":"...","offset":0}} → id (len por defecto = largo del patrón)
- move_clip {id, track, start} · remove_clip {id} · set_track {track, name?, mute?}
- set_mixer {track (0 = master, 1..8), name?, volume?, pan?, mute?, solo?}
- add_effect {track, effect} · set_effect {track, index, effect} · remove_effect {track, index}. effect: {"type":"eq",low_db,mid_db,high_db (±24)} | {"type":"compressor",threshold_db,ratio,attack_ms,release_ms} | {"type":"reverb",size,mix} | {"type":"delay",time_beats,feedback,mix} | {"type":"distortion",drive,mix} | {"type":"filter","mode":"low_pass|high_pass|band_pass",cutoff,resonance} | {"type":"chorus",rate (Hz 0.05-10),depth,mix} | {"type":"limiter",ceiling_db (-24..0),release_ms,gain_db (0..24: empuja la entrada para ganar volumen)} | {"type":"bitcrusher",bits (1-16),downsample (1-64),mix} | {"type":"plugin","path":"C:/.../Efecto.vst3"} (efecto VST3 externo).
- set_plugin_params {channel} o {track, index}, params: {"<id>": valor 0..1, …} → cambia parámetros de un plugin (ids y nombres con plugin_info). Lo que el usuario toque en la ventana del plugin se guarda con el proyecto.
- set_automation {target, points:[{tick,value},…]} → carril de automatización (reemplaza el del mismo target; points vacío lo borra). Lineal entre puntos, se mantiene antes del primero y tras el último. target: {"type":"track_volume",track} (0..2) | {"type":"track_pan",track} (-1..1) | {"type":"channel_volume",channel} | {"type":"channel_pan",channel} | {"type":"effect",track,index,param} (param = campo numérico del efecto, p. ej. "cutoff", "mix", "drive"; mismo rango que el efecto). Ej.: barrido de filtro del compás 1 al 5: target effect cutoff, points [{tick:0,value:200},{tick:1536,value:12000}]. Verlas: get_project {section:"automation"}."#;

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({ "name": name, "description": desc, "inputSchema": { "type": "object", "properties": props, "required": required } })
}

pub fn tools() -> Value {
    let mode = json!({ "type": "object", "description": "{\"mode\":\"song\"} o {\"mode\":\"pattern\",\"id\":N}. Por defecto: la canción si hay clips, si no el patrón actual." });
    json!({ "tools": [
        tool("get_project", "Estado del proyecto (canales, patrones con notas, playlist, mezclador) y de la interfaz (patrón actual, modo, reproducción).", json!({ "section": { "type": "string", "enum": ["all", "channels", "patterns", "playlist", "mixer", "automation"] } }), &[]),
        tool("apply", APPLY_DOC, json!({ "commands": { "type": "array", "items": { "type": "object" } } }), &["commands"]),
        tool("undo", "Deshace el último lote.", json!({}), &[]),
        tool("redo", "Rehace.", json!({}), &[]),
        tool("list_sounds", "Presets de instrumentos (con sus parámetros), efectos con valores por defecto y samples de las carpetas del usuario.", json!({}), &[]),
        tool("transport", "Reproducción. action: play|pause (se queda donde está)|stop (vuelve al principio)|seek|none. mode cambia entre patrón y canción; pattern selecciona el patrón actual.", json!({ "action": { "type": "string", "enum": ["play", "pause", "stop", "seek", "none"] }, "tick": { "type": "number" }, "mode": mode, "pattern": { "type": "integer" } }), &["action"]),
        tool("export", "Exporta a WAV, MP3 o MP4 (según la extensión de path, o format).", json!({ "path": { "type": "string" }, "format": { "type": "string", "enum": ["wav", "mp3", "mp4"] }, "mode": mode }), &["path"]),
        tool("analyze_mix", "Renderiza y devuelve pico y RMS (dBFS) por pista del mezclador. Úsalo para equilibrar: master con pico ≈ -1 dB, nada a 0.", json!({ "mode": mode }), &[]),
        tool("save_project", "Guarda el proyecto (.estudio). Sin path usa el archivo actual.", json!({ "path": { "type": "string" } }), &[]),
        tool("open_project", "Abre un proyecto .estudio.", json!({ "path": { "type": "string" } }), &["path"]),
        tool("new_project", "Proyecto nuevo (kick, snare, clap, hat, synth y un patrón vacío).", json!({}), &[]),
        tool("screenshot", "Captura la ventana de la app y la devuelve como imagen.", json!({}), &[]),
        tool("analyze_audio", "Analiza un archivo de audio (una canción para remezclar): devuelve bpm, tonalidad (key.name, p. ej. \"La menor\"; key.tonic 0=Do…11=Si; key.minor) y duración en segundos.", json!({ "path": { "type": "string", "description": "Ruta absoluta del WAV/MP3/FLAC" } }), &["path"]),
        tool("separate_stems", "Separa una canción en 4 pistas con IA (Demucs): drums, bass, other, vocals. Devuelve la ruta WAV de cada una, guardadas en samples/stems/ del proyecto. Tarda segundos con GPU; la primera vez instala Demucs (~3 GB, varios minutos).", json!({ "path": { "type": "string", "description": "Ruta absoluta de la canción" } }), &["path"]),
        tool("list_plugins", "Plugins VST3 disponibles (.vst3): los de plugins/ de la carpeta del proyecto, las carpetas de ajustes (plugin_dirs) y la carpeta VST3 del sistema.", json!({}), &[]),
        tool("plugin_info", "Nombre, parámetros (id, nombre, valor 0..1, texto que muestra el plugin) y presets de fábrica (programs) de un plugin cargado. Para cargar el preset i de n, pon el parámetro con preset:true a i/(n-1). Instrumento: {channel}. Efecto: {track, index}.", json!({ "channel": { "type": "integer" }, "track": { "type": "integer" }, "index": { "type": "integer" } }), &[]),
        tool("open_plugin_window", "Abre la ventana propia de un plugin para que el usuario la vea y toque. Instrumento: {channel}. Efecto: {track, index}.", json!({ "channel": { "type": "integer" }, "track": { "type": "integer" }, "index": { "type": "integer" } }), &[]),
        tool("get_settings", "Ajustes de la app (tema, audio, carpetas de samples, ffmpeg, autoguardado…) y dispositivos de audio disponibles.", json!({}), &[]),
        tool("set_settings", "Cambia ajustes: pasa solo los campos a cambiar, con los nombres de get_settings (p. ej. {\"ffmpeg_path\":\"C:/ffmpeg/bin/ffmpeg.exe\"} o {\"sample_dirs\":[\"C:/samples\"]}). {\"theme\":\"Grafito|Medianoche|Atardecer|Neón|Bosque|Carbón\"} cambia los colores de la interfaz.", json!({}), &[]),
    ] })
}

/// Sends one request to the app; if it isn't running and `spawn`, launches it and retries for up to 10 s.
pub fn call(port: u16, method: &str, params: Value, spawn: bool) -> Result<Value, String> {
    let connect = || TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(500));
    let mut stream = match connect() {
        Ok(s) => s,
        Err(_) if spawn => {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut cmd = std::process::Command::new(exe);
            if let Some(f) = folder_project() {
                cmd.arg(f);
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0000_0008); // DETACHED_PROCESS
                // Windows hands every inheritable handle to the child, Stdio::null() or not: without
                // this the app would keep our stdout pipe open and the MCP client would never see EOF.
                use std::os::windows::io::AsRawHandle;
                unsafe extern "system" {
                    fn SetHandleInformation(h: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
                }
                for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
                    unsafe { SetHandleInformation(h, 1, 0) }; // HANDLE_FLAG_INHERIT off
                }
            }
            cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            cmd.spawn().map_err(|e| format!("No pude abrir Estudio: {e}"))?;
            let t = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if let Ok(s) = connect() {
                    break s;
                }
                if t.elapsed() > Duration::from_secs(10) {
                    return Err(format!("No puedo conectar con Estudio en el puerto {port}"));
                }
            }
        }
        Err(_) => return Err(format!("No puedo conectar con Estudio en el puerto {port}")),
    };
    // Stem separation can take minutes (and installing Demucs the first time, longer).
    stream.set_read_timeout(Some(Duration::from_secs(3600))).ok();
    let mut req = json!({ "id": 1, "method": method });
    if !params.is_null() {
        req["params"] = params;
    }
    writeln!(stream, "{req}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).map_err(|e| format!("sin respuesta de Estudio: {e}"))?;
    let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    match v.get("error") {
        Some(e) => Err(e.as_str().unwrap_or("error").to_string()),
        None => Ok(v["result"].clone()),
    }
}

fn same_path(a: &str, b: &Path) -> bool {
    let norm = |p: &Path| {
        let s = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().replace('\\', "/");
        s.trim_start_matches("//?/").to_lowercase()
    };
    norm(Path::new(a)) == norm(b)
}

/// Makes the app show this folder's project: saves whatever else was open, then opens `file`.
pub fn ensure_project(port: u16, file: &Path, spawn: bool) -> Result<(), String> {
    let r = call(port, "get_project", json!({ "section": "mixer" }), spawn)?;
    let current = r["ui"]["file"].as_str();
    if current.is_some_and(|c| same_path(c, file)) {
        return Ok(());
    }
    match current {
        Some(_) => call(port, "save", json!({}), false)?,
        // Untitled work is never dropped: keep it next to the settings.
        None => {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let stash = crate::settings::config_dir().join(format!("sin-titulo-{secs}.estudio"));
            std::fs::create_dir_all(crate::settings::config_dir()).map_err(|e| e.to_string())?;
            call(port, "save", json!({ "path": stash }), false)?
        }
    };
    call(port, "open", json!({ "path": file }), false).map(|_| ())
}

/// The project of the folder Claude Code runs in, if this is a project folder.
fn folder_project() -> Option<std::path::PathBuf> {
    let f = std::env::current_dir().ok()?.join(crate::folder::PROJECT_FILE);
    f.is_file().then_some(f)
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

fn call_tool(port: u16, name: &str, args: Value, spawn: bool) -> Result<Value, String> {
    let (method, params) = match name {
        "save_project" => ("save", args),
        "open_project" => ("open", args),
        "new_project" => ("new", Value::Null),
        "undo" | "redo" | "list_sounds" | "get_settings" => (name, Value::Null),
        "set_settings" => ("set_settings", json!({ "settings": args })),
        "screenshot" => {
            let r = call(port, "screenshot", json!({}), spawn)?;
            let path = r["path"].as_str().ok_or("captura sin ruta")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            return Ok(json!([{ "type": "image", "data": base64(&bytes), "mimeType": "image/png" }]));
        }
        "get_project" | "apply" | "transport" | "export" | "analyze_mix" | "analyze_audio" | "separate_stems" | "plugin_info" | "open_plugin_window" => (name, args),
        "list_plugins" => (name, Value::Null),
        _ => return Err(format!("herramienta desconocida: {name}")),
    };
    let r = call(port, method, params, spawn)?;
    Ok(json!([{ "type": "text", "text": r.to_string() }]))
}

/// Handles one JSON-RPC line. `None` for notifications.
#[cfg(test)]
pub fn handle_line(line: &str, port: u16, spawn: bool) -> Option<String> {
    handle_line_in(line, port, spawn, None)
}

/// Like `handle_line`; with `project`, every tool call first makes sure the app shows that project.
pub fn handle_line_in(line: &str, port: u16, spawn: bool, project: Option<&Path>) -> Option<String> {
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } }).to_string()),
    };
    let id = v.get("id").cloned()?;
    let method = v["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "estudio", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        }),
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let name = v["params"]["name"].as_str().unwrap_or("");
            let args = v["params"].get("arguments").cloned().unwrap_or(json!({}));
            let ready = match project {
                Some(f) => ensure_project(port, f, spawn).map_err(|e| format!("No pude abrir el proyecto de esta carpeta en Estudio: {e}")),
                None => Ok(()),
            };
            match ready.and_then(|_| call_tool(port, name, args, spawn)) {
                Ok(content) => json!({ "content": content, "isError": false }),
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            }
        }
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("método desconocido: {method}") } }).to_string()),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
}

pub fn run() -> std::io::Result<()> {
    let port = Settings::load().port;
    let project = folder_project();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(resp) = handle_line_in(&line, port, true, project.as_deref()) {
            writeln!(out, "{resp}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tools_list_has_all_tools() {
        let t = tools();
        let names: Vec<&str> = t["tools"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
        for n in ["get_project", "apply", "undo", "redo", "list_sounds", "transport", "export", "analyze_mix", "save_project", "open_project", "new_project", "screenshot", "analyze_audio", "separate_stems", "list_plugins", "plugin_info", "open_plugin_window", "get_settings", "set_settings"] {
            assert!(names.contains(&n), "{n}");
        }
        for x in t["tools"].as_array().unwrap() {
            assert_eq!(x["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn mcp_initialize_response() {
        let out = handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#, 1, false).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["id"], 1);
        assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
        assert!(v["result"]["capabilities"]["tools"].is_object());
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, 1, false).is_none());
        let v: serde_json::Value = serde_json::from_str(&handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"nope"}"#, 1, false).unwrap()).unwrap();
        assert_eq!(v["error"]["code"], -32601);
    }

    #[test]
    fn bridge_reports_unreachable() {
        let e = call(1, "undo", json!({}), false).unwrap_err();
        assert!(e.contains("No puedo conectar"), "{e}");
        let out = handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"undo","arguments":{}}}"#, 1, false).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["result"]["isError"], true);
    }

    fn fake_app(port: u16, current: Option<&str>) -> std::sync::mpsc::Receiver<&'static str> {
        let rx = crate::server::spawn(port, None).unwrap();
        let (tx, seen) = std::sync::mpsc::channel();
        let current = current.map(String::from);
        std::thread::spawn(move || {
            while let Ok(p) = rx.recv() {
                let name = p.req.name();
                let _ = tx.send(name);
                let r = if name == "get_project" { json!({ "ui": { "file": current } }) } else { json!({}) };
                let _ = p.reply.send(Ok(r));
            }
        });
        seen
    }

    #[test]
    fn bridge_switches_app_to_folder_project() {
        let seen = fake_app(47913, Some("C:/otra/proyecto.estudio"));
        ensure_project(47913, Path::new("C:/cancion/proyecto.estudio"), false).unwrap();
        let got: Vec<&str> = seen.try_iter().collect();
        assert_eq!(got, ["get_project", "save", "open"]);
    }

    #[test]
    fn bridge_leaves_same_project_alone() {
        let seen = fake_app(47914, Some("C:/cancion/proyecto.estudio"));
        ensure_project(47914, Path::new("C:/cancion/proyecto.estudio"), false).unwrap();
        assert_eq!(seen.try_iter().collect::<Vec<_>>(), ["get_project"]);
        // An untitled project is stashed before switching, never dropped.
        let seen = fake_app(47915, None);
        ensure_project(47915, Path::new("C:/cancion/proyecto.estudio"), false).unwrap();
        assert_eq!(seen.try_iter().collect::<Vec<_>>(), ["get_project", "save", "open"]);
    }

    #[test]
    fn tool_call_refused_when_folder_project_unreachable() {
        let line = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"apply","arguments":{"commands":[]}}}"#;
        let out = handle_line_in(line, 1, false, Some(Path::new("C:/cancion/proyecto.estudio"))).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["result"]["isError"], true);
        assert!(v["result"]["content"][0]["text"].as_str().unwrap().contains("proyecto"), "{v}");
    }

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}
