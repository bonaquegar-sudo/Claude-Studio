use crate::project::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    SetTempo { bpm: f32 },
    SetSwing { amount: f32 },
    AddChannel { name: String, instrument: Instrument, mixer_track: Option<usize> },
    RemoveChannel { id: u32 },
    SetChannel {
        id: u32,
        name: Option<String>,
        instrument: Option<Instrument>,
        volume: Option<f32>,
        pan: Option<f32>,
        mute: Option<bool>,
        mixer_track: Option<usize>,
    },
    AddPattern { name: String, length_steps: u32 },
    RemovePattern { id: u32 },
    SetPattern { id: u32, name: Option<String>, length_steps: Option<u32> },
    ToggleStep { pattern: u32, channel: u32, step: u32 },
    AddNotes { pattern: u32, notes: Vec<Note> },
    RemoveNotes { pattern: u32, channel: Option<u32>, from: u32, to: u32, key: Option<u8> },
    AddClip { track: usize, start: u32, len: Option<u32>, source: ClipSource },
    MoveClip { id: u32, track: usize, start: u32 },
    RemoveClip { id: u32 },
    SetTrack { track: usize, name: Option<String>, mute: Option<bool> },
    SetMixer {
        track: usize,
        name: Option<String>,
        volume: Option<f32>,
        pan: Option<f32>,
        mute: Option<bool>,
        solo: Option<bool>,
    },
    AddEffect { track: usize, effect: Effect },
    SetEffect { track: usize, index: usize, effect: Effect },
    RemoveEffect { track: usize, index: usize },
    /// Merges parameter values (normalized 0..1) into a plugin: an instrument (`channel`) or an effect (`track` + `index`).
    SetPluginParams {
        channel: Option<u32>,
        track: Option<usize>,
        index: Option<usize>,
        #[serde(deserialize_with = "param_keys")]
        params: std::collections::BTreeMap<u32, f64>,
    },
    /// Replaces the lane for `target` (empty `points` removes it).
    SetAutomation { target: AutoTarget, points: Vec<AutoPoint> },
}

/// Checks the target exists and every value is in range for it.
fn check_automation(p: &Project, target: &AutoTarget, points: &[AutoPoint]) -> Result<(), String> {
    for pt in points {
        end_ok(pt.tick, 0)?;
        match target {
            AutoTarget::TrackVolume { track } => { mixer_ok(p, *track)?; range("volume", pt.value, 0.0, 2.0)?; }
            AutoTarget::TrackPan { track } => { mixer_ok(p, *track)?; range("pan", pt.value, -1.0, 1.0)?; }
            AutoTarget::ChannelVolume { channel } => { channel_idx(p, *channel)?; range("volume", pt.value, 0.0, 2.0)?; }
            AutoTarget::ChannelPan { channel } => { channel_idx(p, *channel)?; range("pan", pt.value, -1.0, 1.0)?; }
            AutoTarget::Effect { track, index, param } => {
                let t = mixer_ok(p, *track)?;
                let mut e = p.mixer[t].effects.get(*index).cloned().ok_or(format!("efecto {index} no existe"))?;
                *param_mut(&mut e, param).ok_or(format!("el efecto no tiene un parámetro numérico '{param}'"))? = pt.value;
                check_effect(&e)?;
            }
        }
    }
    Ok(())
}

pub const STEP_VELOCITY: f32 = 0.8;
/// Song length cap: 1000 bars of 4/4. Keeps renders, exports and the playlist bounded.
pub const MAX_TICKS: u32 = 1000 * 4 * PPQ;
const MAX_PATTERN_STEPS: u32 = 1024;

fn end_ok(start: u32, len: u32) -> Result<(), String> {
    match start.checked_add(len) {
        Some(e) if e <= MAX_TICKS => Ok(()),
        _ => Err(format!("posición fuera de la canción (máximo {MAX_TICKS} ticks = 1000 compases)")),
    }
}

fn range(name: &str, v: f32, lo: f32, hi: f32) -> Result<f32, String> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(format!("{name} {v} fuera de rango ({lo}..{hi})"))
    }
}

fn channel_idx(p: &Project, id: u32) -> Result<usize, String> {
    p.channels.iter().position(|c| c.id == id).ok_or(format!("canal {id} no existe"))
}

fn pattern_idx(p: &Project, id: u32) -> Result<usize, String> {
    p.patterns.iter().position(|c| c.id == id).ok_or(format!("patrón {id} no existe"))
}

fn mixer_ok(p: &Project, t: usize) -> Result<usize, String> {
    if t < p.mixer.len() { Ok(t) } else { Err(format!("pista de mezclador {t} no existe")) }
}

fn track_ok(p: &Project, t: usize) -> Result<usize, String> {
    if t < p.tracks.len() { Ok(t) } else { Err(format!("pista de playlist {t} no existe")) }
}

fn check_note(p: &Project, pattern_len: u32, n: &Note) -> Result<(), String> {
    channel_idx(p, n.channel)?;
    check_note_values(pattern_len, n)
}

fn check_note_values(pattern_len: u32, n: &Note) -> Result<(), String> {
    if n.start >= pattern_len * STEP {
        return Err(format!("nota en tick {} fuera del patrón ({} ticks)", n.start, pattern_len * STEP));
    }
    if n.len > MAX_PATTERN_STEPS * STEP {
        return Err("nota demasiado larga".into());
    }
    if n.key > 127 {
        return Err(format!("nota {} fuera de rango (0..127)", n.key));
    }
    if n.len == 0 {
        return Err("nota con duración 0".into());
    }
    range("velocity", n.velocity, 0.0, 1.0)?;
    Ok(())
}

fn check_effect(e: &Effect) -> Result<(), String> {
    match *e {
        Effect::Eq { low_db, mid_db, high_db } => {
            for v in [low_db, mid_db, high_db] {
                range("eq dB", v, -24.0, 24.0)?;
            }
        }
        Effect::Compressor { threshold_db, ratio, attack_ms, release_ms } => {
            range("threshold_db", threshold_db, -60.0, 0.0)?;
            range("ratio", ratio, 1.0, 20.0)?;
            range("attack_ms", attack_ms, 0.1, 200.0)?;
            range("release_ms", release_ms, 5.0, 2000.0)?;
        }
        Effect::Reverb { size, mix } => {
            range("size", size, 0.0, 1.0)?;
            range("mix", mix, 0.0, 1.0)?;
        }
        Effect::Delay { time_beats, feedback, mix } => {
            range("time_beats", time_beats, 0.0625, 4.0)?;
            range("feedback", feedback, 0.0, 0.95)?;
            range("mix", mix, 0.0, 1.0)?;
        }
        Effect::Distortion { drive, mix } => {
            range("drive", drive, 0.0, 1.0)?;
            range("mix", mix, 0.0, 1.0)?;
        }
        Effect::Filter { cutoff, resonance, .. } => {
            range("cutoff", cutoff, 20.0, 20000.0)?;
            range("resonance", resonance, 0.0, 1.0)?;
        }
        Effect::Chorus { rate, depth, mix } => {
            range("rate", rate, 0.05, 10.0)?;
            range("depth", depth, 0.0, 1.0)?;
            range("mix", mix, 0.0, 1.0)?;
        }
        Effect::Limiter { ceiling_db, release_ms, gain_db } => {
            range("ceiling_db", ceiling_db, -24.0, 0.0)?;
            range("gain_db", gain_db, 0.0, 24.0)?;
            range("release_ms", release_ms, 1.0, 1000.0)?;
        }
        Effect::Bitcrusher { bits, downsample, mix } => {
            range("bits", bits, 1.0, 16.0)?;
            range("downsample", downsample, 1.0, 64.0)?;
            range("mix", mix, 0.0, 1.0)?;
        }
        Effect::Plugin { ref params, .. } => check_params(params)?,
    }
    Ok(())
}

fn check_params(params: &std::collections::BTreeMap<u32, f64>) -> Result<(), String> {
    for (id, v) in params {
        if !(0.0..=1.0).contains(v) {
            return Err(format!("parámetro {id} del plugin fuera de rango 0..1: {v}"));
        }
    }
    Ok(())
}

fn check_instrument(i: &Instrument) -> Result<(), String> {
    match i {
        Instrument::Synth(s) => {
            range("attack", s.attack, 0.0, 10.0)?;
            range("decay", s.decay, 0.0, 10.0)?;
            range("sustain", s.sustain, 0.0, 1.0)?;
            range("release", s.release, 0.0, 10.0)?;
            range("cutoff", s.cutoff, 20.0, 20000.0)?;
            range("resonance", s.resonance, 0.0, 1.0)?;
            range("osc_mix", s.osc_mix, 0.0, 1.0)?;
            range("osc2_detune", s.osc2_detune, -24.0, 24.0)?;
            range("glide", s.glide, 0.0, 2.0)?;
        }
        Instrument::Drum { tune, decay, .. } => {
            range("tune", *tune, 0.25, 4.0)?;
            range("decay", *decay, 0.1, 4.0)?;
        }
        Instrument::Sampler { root_key, .. } => {
            if *root_key > 127 {
                return Err("root_key fuera de rango".into());
            }
        }
        Instrument::Plugin { params, .. } => check_params(params)?,
    }
    Ok(())
}

/// Applies one command. Returns the id of anything created.
pub fn apply(p: &mut Project, c: Command) -> Result<Option<u32>, String> {
    match c {
        Command::SetTempo { bpm } => p.tempo = range("bpm", bpm, 20.0, 999.0)?,
        Command::SetSwing { amount } => p.swing = range("swing", amount, 0.0, 1.0)?,
        Command::AddChannel { name, instrument, mixer_track } => {
            check_instrument(&instrument)?;
            let mixer_track = match mixer_track {
                Some(t) => mixer_ok(p, t)?,
                None => 0,
            };
            let id = p.take_id();
            let color = PALETTE[p.channels.len() % PALETTE.len()];
            p.channels.push(Channel { id, name, instrument, volume: 0.8, pan: 0.0, mute: false, mixer_track, color });
            return Ok(Some(id));
        }
        Command::RemoveChannel { id } => {
            let i = channel_idx(p, id)?;
            p.channels.remove(i);
            p.automation.retain(|a| !matches!(a.target, AutoTarget::ChannelVolume { channel } | AutoTarget::ChannelPan { channel } if channel == id));
            for pt in &mut p.patterns {
                pt.notes.retain(|n| n.channel != id);
            }
        }
        Command::SetChannel { id, name, instrument, volume, pan, mute, mixer_track } => {
            let i = channel_idx(p, id)?;
            if let Some(t) = mixer_track {
                mixer_ok(p, t)?;
            }
            if let Some(inst) = &instrument {
                check_instrument(inst)?;
            }
            let ch = &mut p.channels[i];
            if let Some(v) = name { ch.name = v; }
            if let Some(v) = instrument { ch.instrument = v; }
            if let Some(v) = volume { ch.volume = range("volume", v, 0.0, 2.0)?; }
            if let Some(v) = pan { ch.pan = range("pan", v, -1.0, 1.0)?; }
            if let Some(v) = mute { ch.mute = v; }
            if let Some(v) = mixer_track { ch.mixer_track = v; }
        }
        Command::AddPattern { name, length_steps } => {
            range("length_steps", length_steps as f32, 1.0, MAX_PATTERN_STEPS as f32)?;
            let id = p.take_id();
            p.patterns.push(Pattern { id, name, length_steps, notes: vec![] });
            return Ok(Some(id));
        }
        Command::RemovePattern { id } => {
            let i = pattern_idx(p, id)?;
            p.patterns.remove(i);
            p.clips.retain(|c| !matches!(c.source, ClipSource::Pattern { pattern } if pattern == id));
        }
        Command::SetPattern { id, name, length_steps } => {
            let i = pattern_idx(p, id)?;
            if let Some(v) = length_steps {
                range("length_steps", v as f32, 1.0, MAX_PATTERN_STEPS as f32)?;
                p.patterns[i].length_steps = v;
            }
            if let Some(v) = name { p.patterns[i].name = v; }
        }
        Command::ToggleStep { pattern, channel, step } => {
            let i = pattern_idx(p, pattern)?;
            channel_idx(p, channel)?;
            if step >= p.patterns[i].length_steps {
                return Err(format!("paso {step} fuera del patrón ({} pasos)", p.patterns[i].length_steps));
            }
            let start = step * STEP;
            let notes = &mut p.patterns[i].notes;
            let before = notes.len();
            notes.retain(|n| !(n.channel == channel && n.start == start));
            if notes.len() == before {
                notes.push(Note { channel, start, len: STEP, key: 60, velocity: STEP_VELOCITY });
            }
        }
        Command::AddNotes { pattern, notes } => {
            let i = pattern_idx(p, pattern)?;
            for n in &notes {
                check_note(p, p.patterns[i].length_steps, n)?;
            }
            p.patterns[i].notes.extend(notes);
        }
        Command::RemoveNotes { pattern, channel, from, to, key } => {
            let i = pattern_idx(p, pattern)?;
            p.patterns[i].notes.retain(|n| {
                let hit = channel.is_none_or(|c| c == n.channel)
                    && key.is_none_or(|k| k == n.key)
                    && n.start >= from
                    && n.start < to;
                !hit
            });
        }
        Command::AddClip { track, start, len, source } => {
            track_ok(p, track)?;
            let len = match &source {
                ClipSource::Pattern { pattern } => {
                    let pt = &p.patterns[pattern_idx(p, *pattern)?];
                    len.unwrap_or(pt.length_steps * STEP)
                }
                ClipSource::Audio { .. } => len.unwrap_or(4 * p.beats_per_bar as u32 * PPQ),
            };
            if len == 0 {
                return Err("clip con duración 0".into());
            }
            end_ok(start, len)?;
            let id = p.take_id();
            p.clips.push(Clip { id, track, start, len, source });
            return Ok(Some(id));
        }
        Command::MoveClip { id, track, start } => {
            track_ok(p, track)?;
            let c = p.clips.iter_mut().find(|c| c.id == id).ok_or(format!("clip {id} no existe"))?;
            end_ok(start, c.len)?;
            c.track = track;
            c.start = start;
        }
        Command::RemoveClip { id } => {
            let i = p.clips.iter().position(|c| c.id == id).ok_or(format!("clip {id} no existe"))?;
            p.clips.remove(i);
        }
        Command::SetTrack { track, name, mute } => {
            let i = track_ok(p, track)?;
            let t = &mut p.tracks[i];
            if let Some(v) = name { t.name = v; }
            if let Some(v) = mute { t.mute = v; }
        }
        Command::SetMixer { track, name, volume, pan, mute, solo } => {
            let t = mixer_ok(p, track)?;
            let m = &mut p.mixer[t];
            if let Some(v) = name { m.name = v; }
            if let Some(v) = volume { m.volume = range("volume", v, 0.0, 2.0)?; }
            if let Some(v) = pan { m.pan = range("pan", v, -1.0, 1.0)?; }
            if let Some(v) = mute { m.mute = v; }
            if let Some(v) = solo { m.solo = v; }
        }
        Command::AddEffect { track, effect } => {
            check_effect(&effect)?;
            let t = mixer_ok(p, track)?;
            let m = &mut p.mixer[t];
            if m.effects.len() >= 8 {
                return Err("máximo 8 efectos por pista".into());
            }
            let mut effect = effect;
            if let Effect::Plugin { id: id @ 0, .. } = &mut effect {
                *id = p.next_id;
                p.next_id += 1;
            }
            p.mixer[t].effects.push(effect);
        }
        Command::SetEffect { track, index, effect } => {
            check_effect(&effect)?;
            let t = mixer_ok(p, track)?;
            let m = &mut p.mixer[t];
            let slot = m.effects.get_mut(index).ok_or(format!("efecto {index} no existe"))?;
            let mut effect = effect;
            if let (Effect::Plugin { id: new @ 0, .. }, Effect::Plugin { id: old, .. }) = (&mut effect, &*slot) {
                *new = *old;
            }
            *slot = effect;
        }
        Command::SetPluginParams { channel, track, index, params } => {
            check_params(&params)?;
            let target = match (channel, track, index) {
                (Some(id), _, _) => match p.channels.iter_mut().find(|c| c.id == id).map(|c| &mut c.instrument) {
                    Some(Instrument::Plugin { params, .. }) => params,
                    Some(_) => return Err(format!("el canal {id} no es un plugin")),
                    None => return Err(format!("canal {id} no existe")),
                },
                (None, Some(t), Some(i)) => {
                    let t = mixer_ok(p, t)?;
                    match p.mixer[t].effects.get_mut(i) {
                        Some(Effect::Plugin { params, .. }) => params,
                        Some(_) => return Err(format!("el efecto {i} de la pista {t} no es un plugin")),
                        None => return Err(format!("efecto {i} no existe")),
                    }
                }
                _ => return Err("indica channel, o track e index".into()),
            };
            target.extend(params);
        }
        Command::RemoveEffect { track, index } => {
            let t = mixer_ok(p, track)?;
            let m = &mut p.mixer[t];
            if index >= m.effects.len() {
                return Err(format!("efecto {index} no existe"));
            }
            m.effects.remove(index);
            // Lanes follow their effect: drop this one's, shift the ones after it.
            p.automation.retain(|a| !matches!(a.target, AutoTarget::Effect { track: tr, index: i, .. } if tr == t && i == index));
            for a in &mut p.automation {
                if let AutoTarget::Effect { track: tr, index: i, .. } = &mut a.target {
                    if *tr == t && *i > index {
                        *i -= 1;
                    }
                }
            }
        }
        Command::SetAutomation { target, mut points } => {
            check_automation(p, &target, &points)?;
            points.sort_by_key(|pt| pt.tick);
            p.automation.retain(|a| a.target != target);
            if !points.is_empty() {
                p.automation.push(Automation { target, points });
            }
        }
    }
    Ok(None)
}

/// Checks a whole project (e.g. a file Claude or the user edited by hand) with the same limits `apply` uses.
pub fn validate(p: &Project) -> Result<(), String> {
    range("tempo", p.tempo, 20.0, 999.0)?;
    range("swing", p.swing, 0.0, 1.0)?;
    if p.beats_per_bar == 0 {
        return Err("beats_per_bar 0".into());
    }
    if p.mixer.is_empty() || p.tracks.is_empty() {
        return Err("el proyecto necesita mezclador y pistas".into());
    }
    let mut max_id = 0;
    for c in &p.channels {
        mixer_ok(p, c.mixer_track).map_err(|e| format!("canal {}: {e}", c.id))?;
        check_instrument(&c.instrument).map_err(|e| format!("canal {}: {e}", c.id))?;
        range("volume", c.volume, 0.0, 2.0)?;
        range("pan", c.pan, -1.0, 1.0)?;
        max_id = max_id.max(c.id);
    }
    for pt in &p.patterns {
        range("length_steps", pt.length_steps as f32, 1.0, MAX_PATTERN_STEPS as f32).map_err(|e| format!("patrón {}: {e}", pt.id))?;
        for n in &pt.notes {
            check_note_values(pt.length_steps, n).map_err(|e| format!("patrón {}: {e}", pt.id))?;
        }
        max_id = max_id.max(pt.id);
    }
    for c in &p.clips {
        track_ok(p, c.track)?;
        end_ok(c.start, c.len)?;
        if c.len == 0 {
            return Err(format!("clip {} con duración 0", c.id));
        }
        max_id = max_id.max(c.id);
    }
    for m in &p.mixer {
        range("volume", m.volume, 0.0, 2.0)?;
        range("pan", m.pan, -1.0, 1.0)?;
        for e in &m.effects {
            check_effect(e)?;
        }
    }
    if p.next_id <= max_id {
        return Err("next_id debe ser mayor que todos los ids".into());
    }
    Ok(())
}

pub struct History {
    pub project: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    pub limit: usize,
    /// Bumped on every change (apply, undo, redo, replace).
    pub version: u64,
}

impl History {
    pub fn new(project: Project, limit: usize) -> Self {
        History { project, undo: vec![], redo: vec![], limit, version: 0 }
    }

    /// Applies all commands or none; one undo step.
    // ponytail: undo keeps whole-project clones; switch to diffs if projects get huge.
    pub fn apply_batch(&mut self, cmds: Vec<Command>) -> Result<Vec<Option<u32>>, String> {
        self.run(cmds, false)
    }

    /// Like `apply_batch` but folds into the previous undo step (continuous drags).
    pub fn apply_merge(&mut self, cmds: Vec<Command>) -> Result<Vec<Option<u32>>, String> {
        self.run(cmds, true)
    }

    fn run(&mut self, cmds: Vec<Command>, merge: bool) -> Result<Vec<Option<u32>>, String> {
        let mut next = self.project.clone();
        let mut ids = Vec::with_capacity(cmds.len());
        for (i, c) in cmds.into_iter().enumerate() {
            ids.push(apply(&mut next, c).map_err(|e| format!("orden {i}: {e}"))?);
        }
        let prev = std::mem::replace(&mut self.project, next);
        if !merge || self.undo.is_empty() {
            self.undo.push(prev);
            if self.undo.len() > self.limit {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.version += 1;
        Ok(ids)
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.project, prev));
        self.version += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.project, next));
        self.version += 1;
        true
    }

    /// True once something was edited since the last new/open.
    pub fn dirty(&self) -> bool {
        !self.undo.is_empty()
    }

    /// New/open project: clears history.
    pub fn replace(&mut self, p: Project) {
        self.project = p;
        self.undo.clear();
        self.redo.clear();
        self.version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kick(p: &Project) -> u32 {
        p.channels[0].id
    }

    #[test]
    fn plugin_effects_get_ids_and_params_merge() {
        let mut p = Project::new_default();
        let fx = Effect::Plugin { id: 0, path: "C:/plugins/OTT.vst3".into(), params: Default::default(), state: None };
        apply(&mut p, Command::AddEffect { track: 1, effect: fx.clone() }).unwrap();
        let Effect::Plugin { id, .. } = p.mixer[1].effects[0] else { panic!() };
        assert!(id > 0);
        // set_effect keeps the instance id when Claude sends 0
        apply(&mut p, Command::SetEffect { track: 1, index: 0, effect: fx }).unwrap();
        assert!(matches!(p.mixer[1].effects[0], Effect::Plugin { id: i, .. } if i == id));
        apply(&mut p, Command::SetPluginParams { channel: None, track: Some(1), index: Some(0), params: [(7, 0.25)].into() }).unwrap();
        apply(&mut p, Command::SetPluginParams { channel: None, track: Some(1), index: Some(0), params: [(9, 1.0)].into() }).unwrap();
        let Effect::Plugin { params, .. } = &p.mixer[1].effects[0] else { panic!() };
        assert_eq!(params.len(), 2);
        assert!(apply(&mut p, Command::SetPluginParams { channel: None, track: Some(1), index: Some(0), params: [(1, 1.5)].into() }).is_err());

        let synth = apply(&mut p, Command::AddChannel { name: "Dexed".into(), instrument: Instrument::Plugin { path: "C:/plugins/Dexed.vst3".into(), params: Default::default(), state: None }, mixer_track: None }).unwrap().unwrap();
        apply(&mut p, Command::SetPluginParams { channel: Some(synth), track: None, index: None, params: [(3, 0.5)].into() }).unwrap();
        assert!(matches!(&p.channel(synth).unwrap().instrument, Instrument::Plugin { params, .. } if params[&3] == 0.5));
        // a non-plugin target is refused
        let k = kick(&p);
        assert!(apply(&mut p, Command::SetPluginParams { channel: Some(k), track: None, index: None, params: [(3, 0.5)].into() }).is_err());
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn default_project_roundtrips_json() {
        let p = Project::new_default();
        let s = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn toggle_step_adds_then_removes() {
        let mut p = Project::new_default();
        let pat = p.patterns[0].id;
        let ch = kick(&p);
        p.patterns[0].notes.clear();
        apply(&mut p, Command::ToggleStep { pattern: pat, channel: ch, step: 4 }).unwrap();
        assert_eq!(
            p.patterns[0].notes,
            vec![Note { channel: ch, start: 96, len: 24, key: 60, velocity: 0.8 }]
        );
        apply(&mut p, Command::ToggleStep { pattern: pat, channel: ch, step: 4 }).unwrap();
        assert!(p.patterns[0].notes.is_empty());
    }

    #[test]
    fn add_channel_returns_new_id() {
        let mut p = Project::new_default();
        let expected = p.next_id;
        let inst = Instrument::Drum { kind: DrumKind::Kick, tune: 1.0, decay: 1.0 };
        let id = apply(&mut p, Command::AddChannel { name: "K2".into(), instrument: inst.clone(), mixer_track: None })
            .unwrap()
            .unwrap();
        assert_eq!(id, expected);
        apply(&mut p, Command::RemoveChannel { id }).unwrap();
        let id2 = apply(&mut p, Command::AddChannel { name: "K3".into(), instrument: inst, mixer_track: None })
            .unwrap()
            .unwrap();
        assert_ne!(id, id2);
    }

    #[test]
    fn remove_channel_drops_its_notes() {
        let mut p = Project::new_default();
        let pat = p.patterns[0].id;
        let ch = kick(&p);
        apply(&mut p, Command::ToggleStep { pattern: pat, channel: ch, step: 3 }).unwrap();
        apply(&mut p, Command::RemoveChannel { id: ch }).unwrap();
        assert!(p.patterns.iter().all(|pt| pt.notes.iter().all(|n| n.channel != ch)));
    }

    #[test]
    fn batch_is_atomic() {
        let mut h = History::new(Project::new_default(), 100);
        let err = h
            .apply_batch(vec![
                Command::SetTempo { bpm: 90.0 },
                Command::SetChannel {
                    id: 9999,
                    name: None,
                    instrument: None,
                    volume: Some(1.0),
                    pan: None,
                    mute: None,
                    mixer_track: None,
                },
            ])
            .unwrap_err();
        assert!(err.starts_with("orden 1:"), "{err}");
        assert_eq!(h.project.tempo, 140.0);
    }

    #[test]
    fn undo_redo_batch() {
        let mut h = History::new(Project::new_default(), 100);
        h.apply_batch(vec![
            Command::SetTempo { bpm: 90.0 },
            Command::SetSwing { amount: 0.5 },
            Command::SetTempo { bpm: 95.0 },
        ])
        .unwrap();
        assert!(h.undo());
        assert_eq!(h.project.tempo, 140.0);
        assert_eq!(h.project.swing, 0.0);
        assert!(h.redo());
        assert_eq!(h.project.tempo, 95.0);
        h.undo();
        h.apply_batch(vec![Command::SetTempo { bpm: 100.0 }]).unwrap();
        assert!(!h.redo());
    }

    #[test]
    fn rejects_out_of_range_values() {
        let mut p = Project::new_default();
        assert!(apply(&mut p, Command::SetTempo { bpm: 5.0 }).is_err());
        let pat = p.patterns[0].id;
        let ch = kick(&p);
        let bad = Note { channel: ch, start: 0, len: 24, key: 200, velocity: 1.0 };
        assert!(apply(&mut p, Command::AddNotes { pattern: pat, notes: vec![bad] }).is_err());
    }

    #[test]
    fn merged_batches_share_one_undo_step() {
        let mut h = History::new(Project::new_default(), 100);
        h.apply_batch(vec![Command::SetTempo { bpm: 100.0 }]).unwrap();
        h.apply_merge(vec![Command::SetTempo { bpm: 110.0 }]).unwrap();
        h.apply_merge(vec![Command::SetTempo { bpm: 120.0 }]).unwrap();
        assert_eq!(h.project.tempo, 120.0);
        assert!(h.undo());
        assert_eq!(h.project.tempo, 140.0);
    }

    #[test]
    fn presets_are_valid_channels() {
        let mut p = Project::new_default();
        assert!(presets().len() >= 25);
        for (name, inst) in presets() {
            apply(&mut p, Command::AddChannel { name: name.into(), instrument: inst, mixer_track: None }).unwrap();
        }
    }

    #[test]
    fn set_track_renames_and_mutes() {
        let mut p = Project::new_default();
        apply(&mut p, Command::SetTrack { track: 2, name: Some("Batería".into()), mute: Some(true) }).unwrap();
        assert_eq!(p.tracks[2], PlaylistTrack { name: "Batería".into(), mute: true });
        assert!(apply(&mut p, Command::SetTrack { track: 99, name: None, mute: None }).is_err());
    }

    #[test]
    fn positions_are_bounded() {
        let mut p = Project::new_default();
        let (pat, ch) = (p.patterns[0].id, kick(&p));
        let src = ClipSource::Pattern { pattern: pat };
        assert!(apply(&mut p, Command::AddClip { track: 0, start: 40_000_000, len: None, source: src.clone() }).is_err());
        assert!(apply(&mut p, Command::AddClip { track: 0, start: 0, len: Some(u32::MAX), source: src.clone() }).is_err());
        let id = apply(&mut p, Command::AddClip { track: 0, start: 0, len: None, source: src }).unwrap().unwrap();
        assert!(apply(&mut p, Command::MoveClip { id, track: 0, start: u32::MAX - 10 }).is_err());
        let n = Note { channel: ch, start: 16 * STEP, len: 24, key: 60, velocity: 1.0 };
        assert!(apply(&mut p, Command::AddNotes { pattern: pat, notes: vec![n] }).is_err());
        assert!(apply(&mut p, Command::ToggleStep { pattern: pat, channel: ch, step: 16 }).is_err());
        assert!(apply(&mut p, Command::ToggleStep { pattern: pat, channel: ch, step: u32::MAX }).is_err());
    }

    #[test]
    fn validate_rejects_broken_projects() {
        assert!(validate(&Project::new_default()).is_ok());
        let mut p = Project::new_default();
        p.mixer.clear();
        assert!(validate(&p).is_err());
        let mut p = Project::new_default();
        p.patterns[0].length_steps = 0;
        assert!(validate(&p).is_err());
        let mut p = Project::new_default();
        p.tempo = 0.0;
        assert!(validate(&p).is_err());
        let mut p = Project::new_default();
        p.channels[0].mixer_track = 50;
        assert!(validate(&p).is_err());
        let mut p = Project::new_default();
        p.tracks.clear();
        assert!(validate(&p).is_err());
    }

    #[test]
    fn command_json_shape() {
        let c: Command = serde_json::from_str(r#"{"op":"set_tempo","bpm":90}"#).unwrap();
        assert!(matches!(c, Command::SetTempo { bpm } if bpm == 90.0));
        let c: Command = serde_json::from_str(
            r#"{"op":"add_clip","track":0,"start":0,"source":{"type":"pattern","pattern":1}}"#,
        )
        .unwrap();
        assert!(matches!(c, Command::AddClip { len: None, .. }));
    }

    #[test]
    fn automation_is_validated_sorted_and_removable() {
        let mut p = Project::new_default();
        let pts = |v: &[(u32, f32)]| v.iter().map(|&(tick, value)| AutoPoint { tick, value }).collect::<Vec<_>>();
        let vol = AutoTarget::TrackVolume { track: 1 };
        apply(&mut p, Command::SetAutomation { target: vol.clone(), points: pts(&[(384, 1.0), (0, 0.0)]) }).unwrap();
        assert_eq!(p.automation[0].points, pts(&[(0, 0.0), (384, 1.0)]));
        // Same target replaces; empty removes.
        apply(&mut p, Command::SetAutomation { target: vol.clone(), points: pts(&[(0, 0.5)]) }).unwrap();
        assert_eq!(p.automation.len(), 1);
        apply(&mut p, Command::SetAutomation { target: vol, points: vec![] }).unwrap();
        assert!(p.automation.is_empty());
        // Out of range, missing target, unknown parameter.
        assert!(apply(&mut p, Command::SetAutomation { target: AutoTarget::TrackPan { track: 1 }, points: pts(&[(0, 3.0)]) }).is_err());
        assert!(apply(&mut p, Command::SetAutomation { target: AutoTarget::TrackVolume { track: 99 }, points: pts(&[(0, 0.5)]) }).is_err());
        apply(&mut p, Command::AddEffect { track: 1, effect: Effect::Filter { mode: FilterMode::LowPass, cutoff: 1000.0, resonance: 0.1 } }).unwrap();
        let fx = |param: &str| AutoTarget::Effect { track: 1, index: 0, param: param.into() };
        assert!(apply(&mut p, Command::SetAutomation { target: fx("nope"), points: pts(&[(0, 0.5)]) }).is_err());
        assert!(apply(&mut p, Command::SetAutomation { target: fx("cutoff"), points: pts(&[(0, 5.0)]) }).is_err());
        apply(&mut p, Command::SetAutomation { target: fx("cutoff"), points: pts(&[(0, 200.0), (96, 8000.0)]) }).unwrap();
        // Removing the effect drops its lane.
        apply(&mut p, Command::RemoveEffect { track: 1, index: 0 }).unwrap();
        assert!(p.automation.is_empty());
    }
}
