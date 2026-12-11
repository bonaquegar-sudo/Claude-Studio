pub mod drums;
pub mod effects;
pub mod sampler;
pub mod synth;

use crate::project::Instrument;
use sampler::SampleCache;

pub fn midi_to_hz(key: f32) -> f32 {
    440.0 * 2f32.powf((key - 69.0) / 12.0)
}

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn lin_to_db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

/// Cheap deterministic white noise in -1..1.
#[derive(Clone)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Noise(seed.max(1))
    }
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
    Done,
}

#[derive(Clone)]
pub struct Adsr {
    a: f32,
    d: f32,
    s: f32,
    r: f32,
    level: f32,
    stage: Stage,
}

impl Adsr {
    /// Times in seconds, converted to per-sample increments.
    pub fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Self {
        let inc = |t: f32| 1.0 / (t * sr).max(1.0);
        Adsr { a: inc(a), d: inc(d), s, r: inc(r), level: 0.0, stage: Stage::Attack }
    }
    pub fn note_off(&mut self) {
        if self.stage != Stage::Done {
            self.stage = Stage::Release;
        }
    }
    pub fn next(&mut self) -> f32 {
        match self.stage {
            Stage::Attack => {
                self.level += self.a;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level -= self.d * (1.0 - self.s);
                if self.level <= self.s {
                    self.level = self.s;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {}
            Stage::Release => {
                self.level -= self.r;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
        self.level
    }
    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }
    pub fn level(&self) -> f32 {
        self.level
    }
    /// Legato: carry on from `level` with no new attack.
    pub fn continue_at(&mut self, level: f32) {
        self.level = level;
        self.stage = if level > self.s { Stage::Decay } else { Stage::Sustain };
    }
}

/// RBJ cookbook biquad (transposed direct form II).
#[derive(Clone, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn from(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    fn w(f: f32, sr: f32) -> (f32, f32) {
        let w = std::f32::consts::TAU * f.clamp(10.0, sr * 0.49) / sr;
        (w.cos(), w.sin())
    }
    pub fn lowpass(f: f32, q: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let al = s / (2.0 * q);
        Self::from((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn highpass(f: f32, q: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let al = s / (2.0 * q);
        Self::from((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn bandpass(f: f32, q: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let al = s / (2.0 * q);
        Self::from(al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(f: f32, q: f32, db: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let a = 10f32.powf(db / 40.0);
        let al = s / (2.0 * q);
        Self::from(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }
    pub fn lowshelf(f: f32, db: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let a = 10f32.powf(db / 40.0);
        let al = s / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::from(
            a * ((a + 1.0) - (a - 1.0) * c + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - sa),
            (a + 1.0) + (a - 1.0) * c + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - sa,
        )
    }
    pub fn highshelf(f: f32, db: f32, sr: f32) -> Self {
        let (c, s) = Self::w(f, sr);
        let a = 10f32.powf(db / 40.0);
        let al = s / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::from(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }
    /// Swap coefficients, keep state (no clicks on parameter changes).
    pub fn set(&mut self, other: Biquad) {
        let (z1, z2) = (self.z1, self.z2);
        *self = other;
        self.z1 = z1;
        self.z2 = z2;
    }
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// One sounding note of any instrument. Mono; the renderer pans.
pub enum Voice {
    Synth(synth::SynthVoice),
    Drum(drums::DrumVoice),
    Sample(sampler::SampleVoice),
    /// A note for an external plugin: makes no sound itself, the renderer turns it into MIDI.
    Midi(MidiVoice),
}

pub struct MidiVoice {
    pub key: u8,
    pub velocity: f32,
    /// 0 note-on pending, 1 sounding, 2 note-off pending, 3 done.
    pub stage: u8,
}

impl Voice {
    pub fn new(inst: &Instrument, key: u8, velocity: f32, sr: f32, samples: &SampleCache) -> Option<Voice> {
        Some(match inst {
            Instrument::Synth(p) => Voice::Synth(synth::SynthVoice::new(p, key, velocity, sr)),
            Instrument::Drum { kind, tune, decay } => {
                Voice::Drum(drums::DrumVoice::new(*kind, *tune, *decay, key, velocity, sr))
            }
            Instrument::Sampler { path, root_key } => {
                Voice::Sample(samples.voice(path, *root_key, key, velocity, sr)?)
            }
            Instrument::Plugin { .. } => Voice::Midi(MidiVoice { key, velocity, stage: 0 }),
        })
    }
    /// Pitch (Hz) and level of a voice that can slide (synth, 808).
    pub fn mono_state(&self) -> Option<(f32, f32)> {
        match self {
            Voice::Synth(v) => Some(v.state()),
            Voice::Drum(v) => v.state(),
            _ => None,
        }
    }
    /// Legato: start at `hz` and `level` (the note it takes over) and glide to its own pitch.
    pub fn slide_from(&mut self, hz: f32, level: f32, glide_s: f32) {
        match self {
            Voice::Synth(v) => v.slide_from(hz, level, glide_s),
            Voice::Drum(v) => v.slide_from(hz, level, glide_s),
            _ => {}
        }
    }
    pub fn note_off(&mut self) {
        match self {
            Voice::Synth(v) => v.note_off(),
            Voice::Sample(v) => v.note_off(),
            Voice::Drum(v) => v.note_off(),
            Voice::Midi(m) => m.stage = if m.stage == 0 { 3 } else { m.stage.max(2) },
        }
    }
    /// Left and right: samples keep their stereo image, the rest are mono.
    pub fn next_stereo(&mut self) -> (f32, f32) {
        match self {
            Voice::Sample(v) => v.next_stereo(),
            _ => {
                let s = self.next();
                (s, s)
            }
        }
    }
    pub fn next(&mut self) -> f32 {
        match self {
            Voice::Synth(v) => v.next(),
            Voice::Drum(v) => v.next(),
            Voice::Sample(v) => v.next(),
            Voice::Midi(_) => 0.0,
        }
    }
    pub fn done(&self) -> bool {
        match self {
            Voice::Synth(v) => v.done(),
            Voice::Drum(v) => v.done(),
            Voice::Sample(v) => v.done(),
            Voice::Midi(m) => m.stage == 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sampler::{Sample, SampleCache};
    use super::*;
    use crate::project::*;
    use std::path::Path;
    use std::sync::Arc;

    const SR: f32 = 44100.0;

    fn run(v: &mut Voice, secs: f32) -> Vec<f32> {
        (0..(secs * SR) as usize).map(|_| v.next()).collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    #[test]
    fn every_instrument_makes_finite_nonsilent_sound() {
        let cache = SampleCache::default();
        let mut insts: Vec<Instrument> = [
            DrumKind::Kick,
            DrumKind::Snare,
            DrumKind::Clap,
            DrumKind::HatClosed,
            DrumKind::HatOpen,
            DrumKind::Bass808,
        ]
        .into_iter()
        .map(|kind| Instrument::Drum { kind, tune: 1.0, decay: 1.0 })
        .collect();
        for w in [Wave::Sine, Wave::Saw, Wave::Square, Wave::Triangle, Wave::Noise] {
            insts.push(Instrument::Synth(SynthParams { osc1: w, osc2: w, ..SynthParams::default() }));
        }
        for inst in insts {
            let mut v = Voice::new(&inst, 48, 1.0, SR, &cache).unwrap();
            let out = run(&mut v, 0.5);
            let pk = peak(&out);
            assert!(out.iter().all(|s| s.is_finite()), "{inst:?}");
            assert!(pk > 0.05 && pk <= 1.5, "{inst:?} peak {pk}");
        }
    }

    #[test]
    fn synth_releases_to_done() {
        let inst = Instrument::Synth(SynthParams { release: 0.2, ..SynthParams::default() });
        let mut v = Voice::new(&inst, 60, 1.0, SR, &SampleCache::default()).unwrap();
        run(&mut v, 0.1);
        v.note_off();
        run(&mut v, 0.35);
        assert!(v.done());
    }

    #[test]
    fn drum_voices_finish() {
        for kind in [DrumKind::Kick, DrumKind::Snare, DrumKind::Clap, DrumKind::HatClosed, DrumKind::HatOpen, DrumKind::Bass808] {
            let inst = Instrument::Drum { kind, tune: 1.0, decay: 1.0 };
            let mut v = Voice::new(&inst, 36, 1.0, SR, &SampleCache::default()).unwrap();
            v.note_off();
            run(&mut v, 3.0);
            assert!(v.done(), "{kind:?}");
        }
    }

    #[test]
    fn missing_sample_is_silent() {
        let mut cache = SampleCache::default();
        assert!(cache.ensure(Path::new("no_existe.wav")).is_err());
        let inst = Instrument::Sampler { path: "no_existe.wav".into(), root_key: 60 };
        assert!(Voice::new(&inst, 60, 1.0, SR, &cache).is_none());
    }

    #[test]
    fn sampler_pitch() {
        let data: Vec<f32> = (0..44100).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / SR).sin() * 0.8).collect();
        let mut cache = SampleCache::default();
        cache.insert(Path::new("sine.wav"), Arc::new(Sample { data, side: Vec::new(), sr: 44100 }));
        let inst = Instrument::Sampler { path: "sine.wav".into(), root_key: 69 };
        let mut v = Voice::new(&inst, 81, 1.0, SR, &cache).unwrap();
        let out = run(&mut v, 0.4);
        let crossings = out.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
        let hz = crossings / 0.4;
        assert!((hz - 880.0).abs() < 880.0 * 0.02, "{hz}");
    }

    #[test]
    fn db_conversions() {
        assert!((db_to_lin(-6.0) - 0.501).abs() < 0.01);
        assert!((lin_to_db(1.0)).abs() < 1e-6);
        assert!((midi_to_hz(69.0) - 440.0).abs() < 1e-3);
    }

    /// A two-zone SFZ on disk: a low tone (A2, 110 Hz) below C4 and a high one (A4, 440 Hz) from C4 up;
    /// the high zone has a soft layer (vel 1–64, quiet) and a loud one.
    fn sfz_kit() -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("estudio-sfz-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("s")).unwrap();
        let tone = |name: &str, hz: f32, amp: f32| {
            let spec = hound::WavSpec { channels: 1, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
            let mut w = hound::WavWriter::create(dir.join("s").join(name), spec).unwrap();
            for i in 0..44100 * 2 {
                w.write_sample(((i as f32 * hz * std::f32::consts::TAU / 44100.0).sin() * amp * 32767.0) as i16).unwrap();
            }
        };
        tone("low.wav", 110.0, 0.8);
        tone("soft.wav", 440.0, 0.1);
        tone("loud.wav", 440.0, 0.8);
        std::fs::write(dir.join("kit.sfz"), "// prueba\n<global> ampeg_release=0.05\n<group>\n<region> lokey=0 hikey=59 pitch_keycenter=45 sample=s/low.wav\n<group> lokey=60 hikey=127 pitch_keycenter=69\n<region> lovel=1 hivel=64 sample=s/soft.wav\n<region> lovel=65 hivel=127\n sample=s/loud.wav\n").unwrap();
        dir.join("kit.sfz")
    }

    fn hz(out: &[f32], secs: f32) -> f32 {
        out.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / secs
    }

    #[test]
    fn sfz_picks_the_zone_for_each_key_and_velocity() {
        let path = sfz_kit();
        let mut cache = SampleCache::default();
        cache.ensure(&path).unwrap();
        let inst = Instrument::Sampler { path, root_key: 60 };
        let low = run(&mut Voice::new(&inst, 45, 1.0, SR, &cache).unwrap(), 0.5);
        assert!((hz(&low, 0.5) - 110.0).abs() < 4.0, "zona grave: {}", hz(&low, 0.5));
        let up = run(&mut Voice::new(&inst, 81, 1.0, SR, &cache).unwrap(), 0.5);
        assert!((hz(&up, 0.5) - 880.0).abs() < 18.0, "zona aguda una octava arriba: {}", hz(&up, 0.5));
        let peak = |x: &[f32]| x.iter().fold(0f32, |m, s| m.max(s.abs()));
        let soft = run(&mut Voice::new(&inst, 69, 0.3, SR, &cache).unwrap(), 0.2);
        let loud = run(&mut Voice::new(&inst, 69, 0.9, SR, &cache).unwrap(), 0.2);
        assert!(peak(&loud) > peak(&soft) * 2.5, "capas de velocidad: {} vs {}", peak(&soft), peak(&loud));
    }

    #[test]
    fn sfz_notes_stop_when_released() {
        let path = sfz_kit();
        let mut cache = SampleCache::default();
        cache.ensure(&path).unwrap();
        let mut v = Voice::new(&Instrument::Sampler { path, root_key: 60 }, 69, 1.0, SR, &cache).unwrap();
        run(&mut v, 0.2);
        v.note_off();
        let tail = run(&mut v, 0.3);
        assert!(tail[tail.len() / 2..].iter().all(|s| s.abs() < 0.01), "sigue sonando tras soltar la nota");
    }

    /// ESTUDIO_TEST_SFZ=<a.sfz;b.sfz>: real libraries load and every one sounds across its range.
    #[test]
    #[ignore]
    fn real_sfz_libraries_play() {
        for f in std::env::var("ESTUDIO_TEST_SFZ").unwrap().split(';') {
            let mut cache = SampleCache::default();
            let t = std::time::Instant::now();
            cache.ensure(Path::new(f)).unwrap();
            let inst = Instrument::Sampler { path: f.into(), root_key: 60 };
            let sounding = (24..96).step_by(6).filter(|k| Voice::new(&inst, *k, 0.8, SR, &cache).is_some_and(|mut v| run(&mut v, 0.1).iter().any(|s| s.abs() > 0.01))).count();
            println!("{f}: {sounding}/12 notas suenan, cargado en {:?}", t.elapsed());
            // Altura real de A3, A4 y A5 (autocorrelación entre 0.1 s y 0.3 s): debe dar 220, 440 y 880 Hz.
            for key in [57u8, 69, 81] {
                let Some(mut v) = Voice::new(&inst, key, 0.8, SR, &cache) else { continue };
                let x = run(&mut v, 0.3);
                let w = &x[(0.1 * SR) as usize..];
                let n = w.len() / 2;
                let lag = (SR as usize / 2000..SR as usize / 60).max_by(|a, b| {
                    let c = |l: &usize| (0..n).map(|i| w[i] * w[i + l]).sum::<f32>();
                    c(a).total_cmp(&c(b))
                });
                if let Some(l) = lag {
                    println!("  key {key}: {:.0} Hz", SR / l as f32);
                }
            }
            assert!(sounding > 0);
        }
    }
}
