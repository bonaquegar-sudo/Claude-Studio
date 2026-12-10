use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Plugin parameter maps arrive as JSON objects ("12": 0.5); inside tagged enums serde hands the
/// keys over as strings, so parse them here.
pub fn param_keys<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<u32, f64>, D::Error> {
    BTreeMap::<String, f64>::deserialize(d)?
        .into_iter()
        .map(|(k, v)| k.parse().map(|k| (k, v)).map_err(|_| serde::de::Error::custom(format!("id de parámetro inválido: {k}"))))
        .collect()
}

pub const PPQ: u32 = 96;
pub const STEP: u32 = 24;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub tempo: f32,
    pub beats_per_bar: u8,
    pub swing: f32,
    pub channels: Vec<Channel>,
    pub patterns: Vec<Pattern>,
    pub tracks: Vec<PlaylistTrack>,
    pub clips: Vec<Clip>,
    /// index 0 = master
    pub mixer: Vec<MixerTrack>,
    pub next_id: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Channel {
    pub id: u32,
    pub name: String,
    pub instrument: Instrument,
    pub volume: f32,
    pub pan: f32,
    pub mute: bool,
    pub mixer_track: usize,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Instrument {
    Synth(SynthParams),
    Drum { kind: DrumKind, tune: f32, decay: f32 },
    Sampler { path: PathBuf, root_key: u8 },
    /// External VST3 instrument. `params`: id → normalized 0..1; `state`: the plugin's own preset blob (base64).
    Plugin {
        path: PathBuf,
        #[serde(default, deserialize_with = "param_keys")]
        params: BTreeMap<u32, f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<String>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SynthParams {
    pub osc1: Wave,
    pub osc2: Wave,
    pub osc2_detune: f32,
    pub osc_mix: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub glide: f32,
}

impl Default for SynthParams {
    fn default() -> Self {
        SynthParams {
            osc1: Wave::Saw,
            osc2: Wave::Square,
            osc2_detune: 0.07,
            osc_mix: 0.4,
            attack: 0.005,
            decay: 0.3,
            sustain: 0.6,
            release: 0.25,
            cutoff: 3000.0,
            resonance: 0.2,
            glide: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    Sine,
    Saw,
    Square,
    Triangle,
    Noise,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DrumKind {
    Kick,
    Snare,
    Clap,
    HatClosed,
    HatOpen,
    Bass808,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pattern {
    pub id: u32,
    pub name: String,
    pub length_steps: u32,
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub channel: u32,
    pub start: u32,
    pub len: u32,
    pub key: u8,
    pub velocity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PlaylistTrack {
    pub name: String,
    pub mute: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    pub id: u32,
    pub track: usize,
    pub start: u32,
    pub len: u32,
    pub source: ClipSource,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClipSource {
    Pattern { pattern: u32 },
    Audio { path: PathBuf, offset: u32 },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MixerTrack {
    pub name: String,
    pub volume: f32,
    pub pan: f32,
    pub mute: bool,
    pub solo: bool,
    pub effects: Vec<Effect>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    Eq { low_db: f32, mid_db: f32, high_db: f32 },
    Compressor { threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32 },
    Reverb { size: f32, mix: f32 },
    Delay { time_beats: f32, feedback: f32, mix: f32 },
    Distortion { drive: f32, mix: f32 },
    Filter { mode: FilterMode, cutoff: f32, resonance: f32 },
    /// Modulated delay: rate Hz, depth 0..1, mix 0..1.
    Chorus { rate: f32, depth: f32, mix: f32 },
    /// Brickwall peak limiter.
    Limiter { ceiling_db: f32, release_ms: f32 },
    /// Lo-fi: bits 1..16, downsample 1..64 (sample hold).
    Bitcrusher { bits: f32, downsample: f32, mix: f32 },
    /// External VST3 effect. `id` names the running instance (0 = assign one).
    Plugin {
        #[serde(default)]
        id: u32,
        path: PathBuf,
        #[serde(default, deserialize_with = "param_keys")]
        params: BTreeMap<u32, f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FilterMode {
    LowPass,
    HighPass,
    BandPass,
}

pub const PALETTE: [[u8; 3]; 8] = [
    [0x5d, 0xa9, 0xe9],
    [0xe9, 0x8f, 0x5d],
    [0x8f, 0xd6, 0x5d],
    [0xd6, 0x5d, 0xb4],
    [0xe9, 0xd1, 0x5d],
    [0x5d, 0xd6, 0xc4],
    [0xa0, 0x7d, 0xe9],
    [0xe9, 0x5d, 0x6c],
];

impl MixerTrack {
    pub fn new(name: &str) -> Self {
        MixerTrack { name: name.into(), volume: 0.8, pan: 0.0, mute: false, solo: false, effects: vec![] }
    }
}

impl Project {
    pub fn empty() -> Self {
        Project {
            tempo: 140.0,
            beats_per_bar: 4,
            swing: 0.0,
            channels: vec![],
            patterns: vec![],
            tracks: (1..=8).map(|i| PlaylistTrack { name: format!("Pista {i}"), mute: false }).collect(),
            clips: vec![],
            mixer: std::iter::once(MixerTrack::new("Master"))
                .chain((1..=8).map(|i| MixerTrack::new(&format!("Inserción {i}"))))
                .collect(),
            next_id: 1,
        }
    }

    pub fn new_default() -> Self {
        let mut p = Project::empty();
        let drums = [
            ("Kick", DrumKind::Kick),
            ("Snare", DrumKind::Snare),
            ("Clap", DrumKind::Clap),
            ("Hat", DrumKind::HatClosed),
        ];
        for (i, (name, kind)) in drums.into_iter().enumerate() {
            let id = p.take_id();
            p.channels.push(Channel {
                id,
                name: name.into(),
                instrument: Instrument::Drum { kind, tune: 1.0, decay: 1.0 },
                volume: 0.8,
                pan: 0.0,
                mute: false,
                mixer_track: i + 1,
                color: PALETTE[i],
            });
        }
        let id = p.take_id();
        p.channels.push(Channel {
            id,
            name: "Synth".into(),
            instrument: Instrument::Synth(SynthParams::default()),
            volume: 0.7,
            pan: 0.0,
            mute: false,
            mixer_track: 5,
            color: PALETTE[4],
        });
        for (i, ch) in p.channels.iter().take(4).enumerate() {
            p.mixer[i + 1].name = ch.name.clone();
        }
        p.mixer[5].name = "Synth".into();
        let id = p.take_id();
        p.patterns.push(Pattern { id, name: "Patrón 1".into(), length_steps: 16, notes: vec![] });
        p
    }

    pub fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// End of the last clip, in ticks.
    pub fn song_len_ticks(&self) -> u32 {
        self.clips.iter().map(|c| c.start.saturating_add(c.len)).max().unwrap_or(0)
    }

    pub fn pattern(&self, id: u32) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    pub fn channel(&self, id: u32) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }
}

/// Built-in instrument presets shown in the browser and to Claude.
pub fn presets() -> Vec<(&'static str, Instrument)> {
    let drum = |kind, tune, decay| Instrument::Drum { kind, tune, decay };
    let synth = |p: SynthParams| Instrument::Synth(p);
    let d = SynthParams::default();
    vec![
        ("Kick", drum(DrumKind::Kick, 1.0, 1.0)),
        ("Kick Boom", drum(DrumKind::Kick, 0.8, 2.0)),
        ("Snare", drum(DrumKind::Snare, 1.0, 1.0)),
        ("Snare Tight", drum(DrumKind::Snare, 1.3, 0.6)),
        ("Clap", drum(DrumKind::Clap, 1.0, 1.0)),
        ("Hat Cerrado", drum(DrumKind::HatClosed, 1.0, 1.0)),
        ("Hat Abierto", drum(DrumKind::HatOpen, 1.0, 1.0)),
        ("808", drum(DrumKind::Bass808, 1.0, 1.0)),
        ("808 Largo", drum(DrumKind::Bass808, 1.0, 2.5)),
        ("Synth Saw", synth(d.clone())),
        ("Pad", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Saw, osc2_detune: 0.12, osc_mix: 0.5, attack: 0.6, decay: 1.0, sustain: 0.8, release: 1.5, cutoff: 1800.0, ..d.clone() })),
        ("Bajo", synth(SynthParams { osc1: Wave::Square, osc2: Wave::Saw, osc2_detune: -12.0, osc_mix: 0.3, attack: 0.002, decay: 0.2, sustain: 0.7, release: 0.1, cutoff: 700.0, resonance: 0.3, ..d.clone() })),
        ("Lead", synth(SynthParams { osc1: Wave::Square, osc2: Wave::Saw, osc2_detune: 0.1, osc_mix: 0.5, attack: 0.01, decay: 0.2, sustain: 0.8, release: 0.2, cutoff: 5000.0, resonance: 0.3, ..d.clone() })),
        ("Keys", synth(SynthParams { osc1: Wave::Triangle, osc2: Wave::Sine, osc2_detune: 12.0, osc_mix: 0.3, attack: 0.005, decay: 0.8, sustain: 0.3, release: 0.4, cutoff: 4000.0, ..d.clone() })),
        ("Pluck", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Square, osc_mix: 0.3, attack: 0.001, decay: 0.25, sustain: 0.0, release: 0.2, cutoff: 2500.0, resonance: 0.4, ..d.clone() })),
        ("Sub", synth(SynthParams { osc1: Wave::Sine, osc2: Wave::Sine, osc2_detune: 0.0, osc_mix: 0.0, attack: 0.005, decay: 0.1, sustain: 1.0, release: 0.15, cutoff: 400.0, ..d.clone() })),
        ("Kick Duro", drum(DrumKind::Kick, 1.25, 0.6)),
        ("Clap Largo", drum(DrumKind::Clap, 0.9, 2.0)),
        ("Hat Fino", drum(DrumKind::HatClosed, 1.4, 0.5)),
        ("808 Glide", drum(DrumKind::Bass808, 0.9, 3.0)),
        ("Acid", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Square, osc2_detune: 0.0, osc_mix: 0.0, attack: 0.001, decay: 0.18, sustain: 0.4, release: 0.08, cutoff: 900.0, resonance: 0.85, glide: 0.06, ..d.clone() })),
        ("Reese", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Saw, osc2_detune: 0.25, osc_mix: 0.5, attack: 0.01, decay: 0.3, sustain: 0.9, release: 0.2, cutoff: 1200.0, resonance: 0.2, ..d.clone() })),
        ("Campana", synth(SynthParams { osc1: Wave::Sine, osc2: Wave::Triangle, osc2_detune: 19.0, osc_mix: 0.35, attack: 0.001, decay: 1.5, sustain: 0.0, release: 1.2, cutoff: 9000.0, ..d.clone() })),
        ("Cuerdas", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Saw, osc2_detune: 0.08, osc_mix: 0.5, attack: 0.35, decay: 0.5, sustain: 0.85, release: 0.9, cutoff: 3500.0, ..d.clone() })),
        ("Metales", synth(SynthParams { osc1: Wave::Saw, osc2: Wave::Square, osc2_detune: 0.05, osc_mix: 0.3, attack: 0.06, decay: 0.3, sustain: 0.7, release: 0.25, cutoff: 2800.0, resonance: 0.25, ..d.clone() })),
        ("Órgano", synth(SynthParams { osc1: Wave::Sine, osc2: Wave::Square, osc2_detune: 12.0, osc_mix: 0.25, attack: 0.005, decay: 0.1, sustain: 1.0, release: 0.08, cutoff: 5000.0, ..d.clone() })),
        ("Pad Oscuro", synth(SynthParams { osc1: Wave::Triangle, osc2: Wave::Saw, osc2_detune: -12.0, osc_mix: 0.4, attack: 1.2, decay: 1.0, sustain: 0.9, release: 2.5, cutoff: 900.0, resonance: 0.2, ..d.clone() })),
        ("Ruido FX", synth(SynthParams { osc1: Wave::Noise, osc2: Wave::Noise, osc_mix: 0.0, attack: 0.8, decay: 0.5, sustain: 0.6, release: 1.5, cutoff: 6000.0, resonance: 0.5, ..d })),
    ]
}
