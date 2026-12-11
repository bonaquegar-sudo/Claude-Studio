use super::{midi_to_hz, Biquad, Noise};
use crate::project::DrumKind;
use std::f32::consts::TAU;

/// Synthesized drum. One-shot, except the 808: it sounds while its note is held (then a short
/// release) and can slide from the note it takes over.
/// Pitch: Bass808 plays the note's absolute key; the rest shift relative to key 60.
pub struct DrumVoice {
    kind: DrumKind,
    t: f32,
    dt: f32,
    ph: f32,
    pitch: f32,
    decay: f32,
    gain: f32,
    noise: Noise,
    f1: Biquad,
    f2: Biquad,
    len: f32,
    /// 808 only: pitch it glides toward, glide rate, and release fade (1 = held).
    target: f32,
    glide_k: f32,
    rel: f32,
    rel_step: f32,
    sr: f32,
}

/// 808 release after note-off, in seconds.
const RELEASE_808: f32 = 0.06;

impl DrumVoice {
    pub fn new(kind: DrumKind, tune: f32, decay: f32, key: u8, velocity: f32, sr: f32) -> Self {
        let rel = 2f32.powf((key as f32 - 60.0) / 12.0) * tune;
        let (pitch, f1, f2, len) = match kind {
            DrumKind::Kick => (rel, Biquad::default(), Biquad::default(), 0.35 * decay * 6.0),
            DrumKind::Snare => (rel, Biquad::highpass(1500.0, 0.7, sr), Biquad::default(), 0.18 * decay * 6.0),
            DrumKind::Clap => (rel, Biquad::bandpass(1200.0 * rel, 1.2, sr), Biquad::default(), 0.03 + 0.12 * decay * 6.0),
            DrumKind::HatClosed => (rel, Biquad::highpass(7000.0 * rel, 0.7, sr), Biquad::highpass(7000.0 * rel, 0.7, sr), 0.04 * decay * 6.0),
            DrumKind::HatOpen => (rel, Biquad::highpass(7000.0 * rel, 0.7, sr), Biquad::highpass(7000.0 * rel, 0.7, sr), 0.25 * decay * 6.0),
            DrumKind::Bass808 => (midi_to_hz(key as f32) * tune, Biquad::default(), Biquad::default(), 0.45 * decay * 6.0),
        };
        DrumVoice { kind, t: 0.0, dt: 1.0 / sr, ph: 0.0, pitch, decay, gain: velocity, noise: Noise::new(key as u32 * 31 + kind as u32 + 7), f1, f2, len, target: pitch, glide_k: 0.0, rel: 1.0, rel_step: 0.0, sr }
    }

    fn tau_808(&self) -> f32 {
        0.45 * self.decay
    }
    pub fn note_off(&mut self) {
        if self.kind == DrumKind::Bass808 {
            self.rel_step = 1.0 / (RELEASE_808 * self.sr);
        }
    }
    pub fn state(&self) -> Option<(f32, f32)> {
        (self.kind == DrumKind::Bass808).then(|| (self.pitch, (-self.t / self.tau_808()).exp() * self.rel))
    }
    pub fn slide_from(&mut self, hz: f32, level: f32, glide_s: f32) {
        if self.kind != DrumKind::Bass808 {
            return;
        }
        self.target = self.pitch;
        self.pitch = hz;
        self.glide_k = super::synth::glide_rate(glide_s, self.sr);
        // Carry on at the old note's level, past the attack's pitch punch.
        self.t = (-self.tau_808() * level.max(1e-4).ln()).max(0.1);
    }

    pub fn next(&mut self) -> f32 {
        let t = self.t;
        let d = self.decay;
        let out = match self.kind {
            DrumKind::Kick => {
                let f = (48.0 + 110.0 * (-t / 0.03).exp()) * self.pitch;
                self.ph = (self.ph + f * self.dt) % 1.0;
                let click = if t < 0.004 { self.noise.next() * 0.3 * (1.0 - t / 0.004) } else { 0.0 };
                ((self.ph * TAU).sin() + click) * (-t / (0.35 * d)).exp()
            }
            DrumKind::Snare => {
                self.ph = (self.ph + 185.0 * self.pitch * self.dt) % 1.0;
                let tone = (self.ph * TAU).sin() * (-t / 0.07).exp() * 0.6;
                let n = self.f1.process(self.noise.next()) * (-t / (0.18 * d)).exp();
                tone + n * 0.9
            }
            DrumKind::Clap => {
                let n = self.f1.process(self.noise.next()) * 2.0;
                let mut env = 0.0f32;
                for k in 0..3 {
                    let b = t - k as f32 * 0.01;
                    if b >= 0.0 && b < 0.03 {
                        env = env.max((-b / 0.007).exp());
                    }
                }
                if t >= 0.03 {
                    env = env.max((-(t - 0.03) / (0.12 * d)).exp() * 0.7);
                }
                n * env
            }
            DrumKind::HatClosed | DrumKind::HatOpen => {
                let tau = if self.kind == DrumKind::HatClosed { 0.04 } else { 0.25 };
                let n = self.f2.process(self.f1.process(self.noise.next()));
                n * (-t / (tau * d)).exp() * 0.9
            }
            DrumKind::Bass808 => {
                if self.glide_k > 0.0 {
                    self.pitch *= (self.target / self.pitch).powf(self.glide_k);
                }
                if self.rel_step > 0.0 {
                    self.rel = (self.rel - self.rel_step).max(0.0);
                }
                let f = self.pitch * (1.0 + 0.6 * (-t / 0.02).exp());
                self.ph = (self.ph + f * self.dt) % 1.0;
                ((self.ph * TAU).sin() * 1.6).tanh() * (-t / (0.45 * d)).exp() * 0.9 * self.rel
            }
        };
        self.t += self.dt;
        out * self.gain
    }

    pub fn done(&self) -> bool {
        self.t >= self.len || self.rel <= 0.0
    }
}
