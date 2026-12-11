//! External VST3 plugins: loading, the pool of running instances, scanning and parameter info.
//!
//! Instances are shared (`Arc<Mutex<Plugin>>`) between the UI thread (editor window, parameters,
//! state) and the audio thread, which only ever `try_lock`s: if the UI holds a plugin for a moment,
//! that plugin is silent for one 64-frame slice instead of the audio thread waiting.
// ponytail: plugins run in-process; a crashing plugin takes the app down (autosave limits the loss).
// vst3-host has process isolation if that becomes a problem.

use crate::project::{Effect, Instrument, Project};
use base64::Engine;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vst3_host::Plugin;

pub type Shared = Arc<Mutex<Plugin>>;
pub type Instances = Arc<HashMap<u32, Shared>>;

/// Runs one instance over a stereo block, feeding it `events` (MIDI, frame offset).
/// Returns false (and leaves `io` alone) if the UI holds the plugin right now.
pub fn run(pl: &Shared, io: &mut vst3_host::AudioBuffers, events: impl Iterator<Item = (vst3_host::midi::MidiEvent, i32)>) -> bool {
    let Ok(mut pl) = pl.try_lock() else { return false };
    for (e, at) in events {
        let _ = pl.send_midi_event_at(e, at);
    }
    pl.process_audio(io).is_ok()
}
/// Frames per process call: the renderer's slice.
pub const BLOCK: usize = 64;

struct Slot {
    plugin: Shared,
    path: PathBuf,
    params: BTreeMap<u32, f64>,
    state: Option<String>,
}

/// Running plugin instances by id: a channel id for instruments, the effect's `id` for effects.
#[derive(Default)]
pub struct PluginPool {
    slots: HashMap<u32, Slot>,
    /// Paths that failed to load, so a broken plugin is not retried on every edit.
    failed: HashMap<PathBuf, String>,
    /// Removed instances the audio thread may still hold: freed by `collect` on the UI thread.
    retired: Vec<Shared>,
}

pub fn load(path: &Path, sr: f64) -> Result<Plugin, String> {
    let mut host = vst3_host::Vst3Host::builder()
        .sample_rate(sr)
        .block_size(BLOCK)
        .input_channels(2)
        .output_channels(2)
        .build()
        .map_err(|e| e.to_string())?;
    let mut p = host.load_plugin(path).map_err(|e| format!("no se pudo cargar {}: {e}", path.display()))?;
    p.start_processing().map_err(|e| e.to_string())?;
    Ok(p)
}

/// Every plugin the project uses: (instance id, path, params, state).
fn wanted(p: &Project) -> Vec<(u32, &PathBuf, &BTreeMap<u32, f64>, &Option<String>)> {
    let inst = p.channels.iter().filter_map(|c| match &c.instrument {
        Instrument::Plugin { path, params, state } => Some((c.id, path, params, state)),
        _ => None,
    });
    let fx = p.mixer.iter().flat_map(|m| &m.effects).filter_map(|e| match e {
        Effect::Plugin { id, path, params, state } => Some((*id, path, params, state)),
        _ => None,
    });
    inst.chain(fx).collect()
}

fn decode(s: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD.decode(s).map_err(|e| format!("estado de plugin inválido: {e}"))
}

impl PluginPool {
    /// Makes the running instances match `p`: loads new ones, drops removed ones, pushes changed
    /// state and parameters. Returns load errors.
    pub fn sync(&mut self, p: &Project, sr: f64) -> Vec<String> {
        let want = wanted(p);
        let gone: Vec<u32> = self.slots.iter().filter(|(id, s)| !want.iter().any(|w| w.0 == **id && w.1 == &s.path)).map(|(id, _)| *id).collect();
        for id in gone {
            self.retired.extend(self.slots.remove(&id).map(|s| s.plugin));
        }
        let mut errors = vec![];
        for (id, path, params, state) in want {
            if !self.slots.contains_key(&id) {
                if let Some(e) = self.failed.get(path) {
                    errors.push(e.clone());
                    continue;
                }
                match load(path, sr) {
                    Ok(pl) => {
                        self.slots.insert(id, Slot { plugin: Arc::new(Mutex::new(pl)), path: path.clone(), params: BTreeMap::new(), state: None });
                    }
                    Err(e) => {
                        self.failed.insert(path.clone(), e.clone());
                        errors.push(e);
                        continue;
                    }
                }
            }
            let slot = self.slots.get_mut(&id).unwrap();
            let mut pl = slot.plugin.lock().unwrap_or_else(|e| e.into_inner());
            if *state != slot.state {
                if let Some(s) = state {
                    if let Err(e) = decode(s).and_then(|b| pl.load_state(&b).map_err(|e| e.to_string())) {
                        errors.push(e);
                    }
                }
                slot.state = state.clone();
                slot.params.clear(); // the state may have moved every knob: re-apply the project's values
            }
            let mut todo: Vec<(&u32, &f64)> = params.iter().filter(|(k, v)| slot.params.get(k) != Some(v)).collect();
            if !todo.is_empty() {
                // A preset change rewrites every knob: apply it first so the tweaks on top survive.
                let progs: Vec<u32> = pl.get_parameters().unwrap_or_default().iter().filter(|q| q.flags & PROGRAM_CHANGE != 0).map(|q| q.id).collect();
                todo.sort_by_key(|(k, _)| !progs.contains(k));
            }
            for (k, v) in todo {
                let _ = pl.set_parameter(*k, *v);
            }
            slot.params = params.clone();
        }
        errors
    }

    /// Snapshot of the running instances for the audio thread.
    pub fn instances(&self) -> Instances {
        Arc::new(self.slots.iter().map(|(k, s)| (*k, s.plugin.clone())).collect())
    }

    pub fn get(&self, id: u32) -> Option<&Shared> {
        self.slots.get(&id).map(|s| &s.plugin)
    }

    /// Frees retired instances nobody else holds any more. Call from the UI thread.
    pub fn collect(&mut self) {
        self.retired.retain(|p| Arc::strong_count(p) > 1);
    }

    pub fn clear_failed(&mut self) {
        self.failed.clear();
    }

    /// `p` with every plugin's current state stored in it (knob moves in the plugin's own window
    /// included), so saving and exporting keep the exact sound.
    pub fn capture(&self, p: &Project) -> Project {
        let mut p = p.clone();
        let snap = |id: u32| -> Option<String> {
            let pl = self.get(id)?.lock().ok()?;
            Some(base64::engine::general_purpose::STANDARD.encode(pl.save_state().ok()?))
        };
        for c in &mut p.channels {
            if let Instrument::Plugin { state, .. } = &mut c.instrument {
                if let Some(s) = snap(c.id) {
                    *state = Some(s);
                }
            }
        }
        for e in p.mixer.iter_mut().flat_map(|m| &mut m.effects) {
            if let Effect::Plugin { id, state, .. } = e {
                if let Some(s) = snap(*id) {
                    *state = Some(s);
                }
            }
        }
        p
    }
}

/// VST3 `kIsProgramChange`: the parameter that picks a factory preset.
pub const PROGRAM_CHANGE: u32 = 1 << 15;

/// `.vst3` bundles under `dirs` (and the system VST3 folder).
pub fn scan(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = dirs.to_vec();
    all.extend(vst3_host::discovery::scan_standard_paths());
    let mut v = vst3_host::discovery::scan_directories(&all).unwrap_or_default();
    v.sort();
    v.dedup();
    v
}

/// Name and parameters (id, name, value 0..1, the plugin's own display text) of a running instance.
pub fn describe(pl: &Plugin) -> serde_json::Value {
    let params: Vec<serde_json::Value> = pl
        .get_parameters()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| !p.name.is_empty() && p.name != "-")
        .map(|p| serde_json::json!({ "id": p.id, "name": p.name, "value": p.value, "display": pl.format_parameter(p.id, p.value).unwrap_or_default(), "steps": p.step_count, "preset": p.flags & PROGRAM_CHANGE != 0 }))
        .collect();
    // Factory presets: a plugin's program list, chosen through its program-change parameter.
    let programs: Vec<String> = pl.get_units().unwrap_or_default().into_iter().flat_map(|u| u.programs).collect();
    serde_json::json!({ "name": pl.info().name, "vendor": pl.info().vendor, "params": params, "programs": programs })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_plugin_is_reported_once_and_not_retried() {
        let mut p = Project::new_default();
        p.channels[0].instrument = Instrument::Plugin { path: "C:/no/existe.vst3".into(), params: Default::default(), state: None };
        let mut pool = PluginPool::default();
        let e = pool.sync(&p, 44100.0);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(pool.failed.contains_key(Path::new("C:/no/existe.vst3")));
        assert!(pool.get(p.channels[0].id).is_none());
    }

    /// ESTUDIO_TEST_VST3=<instrumento.vst3>: prints its presets and the parameter that picks them.
    #[test]
    #[ignore]
    fn real_plugin_lists_presets() {
        let pl = load(Path::new(&std::env::var("ESTUDIO_TEST_VST3").unwrap()), 44100.0).unwrap();
        let d = describe(&pl);
        println!("{}", d["programs"]);
        for p in d["params"].as_array().unwrap().iter().filter(|p| p["steps"].as_i64().unwrap_or(0) > 2) {
            println!("{p}");
        }
        assert!(!d["programs"].as_array().unwrap().is_empty());
    }

    /// ESTUDIO_TEST_VST3=<instrumento.vst3>: a preset plus a tweak on top keeps the tweak.
    #[test]
    #[ignore]
    fn preset_is_applied_before_the_tweaks() {
        let path = PathBuf::from(std::env::var("ESTUDIO_TEST_VST3").unwrap());
        let probe = load(&path, 44100.0).unwrap();
        let ps = probe.get_parameters().unwrap();
        let prog = ps.iter().find(|q| q.flags & PROGRAM_CHANGE != 0).expect("sin parámetro de programa");
        let tweak = ps.iter().filter(|q| q.id < prog.id && q.step_count == 0 && !q.is_read_only).nth(3).unwrap().id;
        let mut p = Project::new_default();
        p.channels[0].instrument = Instrument::Plugin { path, params: [(prog.id, 3.0 / prog.step_count as f64), (tweak, 0.77)].into(), state: None };
        let mut pool = PluginPool::default();
        assert!(pool.sync(&p, 44100.0).is_empty());
        let v = pool.get(p.channels[0].id).unwrap().lock().unwrap().get_parameter(tweak).unwrap();
        assert!((v - 0.77).abs() < 0.01, "el preset pisó el ajuste: {v}");
    }
}
