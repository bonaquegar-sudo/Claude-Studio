use super::{midi_to_hz, Adsr, Biquad, Noise};
use crate::project::{SynthParams, Wave};

pub struct SynthVoice {
    wave1: Wave,
    wave2: Wave,
    ph1: f32,
    ph2: f32,
    inc1: f32,
    inc2: f32,
    mix: f32,
    env: Adsr,
    filter: Biquad,
    noise: Noise,
    gain: f32,
}

/// PolyBLEP residual to soften aliasing on saw/square edges.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

fn osc(w: Wave, ph: f32, dt: f32, noise: &mut Noise) -> f32 {
    match w {
        Wave::Sine => (ph * std::f32::consts::TAU).sin(),
        Wave::Saw => 2.0 * ph - 1.0 - blep(ph, dt),
        Wave::Square => {
            let s = if ph < 0.5 { 1.0 } else { -1.0 };
            s + blep(ph, dt) - blep((ph + 0.5) % 1.0, dt)
        }
        Wave::Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
        Wave::Noise => noise.next(),
    }
}

impl SynthVoice {
    pub fn new(p: &SynthParams, key: u8, velocity: f32, sr: f32) -> Self {
        let f = midi_to_hz(key as f32);
        SynthVoice {
            wave1: p.osc1,
            wave2: p.osc2,
            ph1: 0.0,
            ph2: 0.25,
            inc1: f / sr,
            inc2: midi_to_hz(key as f32 + p.osc2_detune) / sr,
            mix: p.osc_mix,
            env: Adsr::new(p.attack, p.decay, p.sustain, p.release, sr),
            filter: Biquad::lowpass(p.cutoff, 0.707 + p.resonance * 8.0, sr),
            noise: Noise::new(key as u32 * 7919 + 1),
            gain: velocity * 0.5,
        }
    }
    pub fn note_off(&mut self) {
        self.env.note_off();
    }
    pub fn next(&mut self) -> f32 {
        let a = osc(self.wave1, self.ph1, self.inc1, &mut self.noise);
        let b = osc(self.wave2, self.ph2, self.inc2, &mut self.noise);
        self.ph1 = (self.ph1 + self.inc1) % 1.0;
        self.ph2 = (self.ph2 + self.inc2) % 1.0;
        let x = a * (1.0 - self.mix) + b * self.mix;
        self.filter.process(x) * self.env.next() * self.gain
    }
    pub fn done(&self) -> bool {
        self.env.done()
    }
}
