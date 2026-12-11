use super::{db_to_lin, lin_to_db, Biquad};
use crate::project::{Effect, FilterMode};
use std::mem::discriminant;

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
const MAX_DELAY_S: f32 = 4.0;

struct Comb {
    buf: Vec<f32>,
    i: usize,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let y = self.buf[self.i];
        self.store = y * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    i: usize,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

struct Reverb {
    combs: [Vec<Comb>; 2],
    aps: [Vec<Allpass>; 2],
}

impl Reverb {
    fn new(sr: f32) -> Self {
        let scale = sr / 44100.0;
        let side = |spread: usize| {
            (
                COMBS.iter().map(|&n| Comb { buf: vec![0.0; ((n + spread) as f32 * scale) as usize], i: 0, store: 0.0 }).collect(),
                ALLPASSES.iter().map(|&n| Allpass { buf: vec![0.0; ((n + spread) as f32 * scale) as usize], i: 0 }).collect(),
            )
        };
        let (cl, al) = side(0);
        let (cr, ar) = side(23);
        Reverb { combs: [cl, cr], aps: [al, ar] }
    }
    fn process(&mut self, x: f32, side: usize, size: f32) -> f32 {
        let fb = 0.7 + 0.28 * size;
        let mut y = 0.0;
        for c in &mut self.combs[side] {
            y += c.process(x * 0.015, fb, 0.2);
        }
        for a in &mut self.aps[side] {
            y = a.process(y);
        }
        y
    }
}

enum State {
    Eq([[Biquad; 3]; 2]),
    Comp { env: f32, att: f32, rel: f32 },
    Reverb(Box<Reverb>),
    Delay { buf: [Vec<f32>; 2], i: usize, len: usize },
    Distortion,
    Filter([Biquad; 2]),
    Chorus { buf: [Vec<f32>; 2], i: usize, phase: f32 },
    Limiter { gain: f32 },
    Crush { held: (f32, f32), n: usize },
}

const CHORUS_BASE_S: f32 = 0.015;
const CHORUS_DEPTH_S: f32 = 0.008;

/// One stateful stereo effect.
pub struct FxUnit {
    e: Effect,
    sr: f32,
    st: State,
}

fn eq_bands(low: f32, mid: f32, high: f32, sr: f32) -> [Biquad; 3] {
    [Biquad::lowshelf(120.0, low, sr), Biquad::peak(1000.0, 0.8, mid, sr), Biquad::highshelf(8000.0, high, sr)]
}

fn filt(mode: FilterMode, cutoff: f32, res: f32, sr: f32) -> Biquad {
    let q = 0.707 + res * 8.0;
    match mode {
        FilterMode::LowPass => Biquad::lowpass(cutoff, q, sr),
        FilterMode::HighPass => Biquad::highpass(cutoff, q, sr),
        FilterMode::BandPass => Biquad::bandpass(cutoff, q, sr),
    }
}

fn coef(ms: f32, sr: f32) -> f32 {
    (-1.0 / (ms * 0.001 * sr)).exp()
}

impl FxUnit {
    pub fn new(e: &Effect, sr: f32, tempo: f32) -> Self {
        let st = match *e {
            Effect::Eq { low_db, mid_db, high_db } => State::Eq([eq_bands(low_db, mid_db, high_db, sr), eq_bands(low_db, mid_db, high_db, sr)]),
            Effect::Compressor { attack_ms, release_ms, .. } => State::Comp { env: 0.0, att: coef(attack_ms, sr), rel: coef(release_ms, sr) },
            Effect::Reverb { .. } => State::Reverb(Box::new(Reverb::new(sr))),
            Effect::Delay { .. } => {
                let n = (MAX_DELAY_S * sr) as usize;
                State::Delay { buf: [vec![0.0; n], vec![0.0; n]], i: 0, len: 1 }
            }
            Effect::Distortion { .. } => State::Distortion,
            Effect::Filter { mode, cutoff, resonance } => State::Filter([filt(mode, cutoff, resonance, sr), filt(mode, cutoff, resonance, sr)]),
            Effect::Chorus { .. } => {
                let n = ((CHORUS_BASE_S + CHORUS_DEPTH_S) * sr) as usize + 2;
                State::Chorus { buf: [vec![0.0; n], vec![0.0; n]], i: 0, phase: 0.0 }
            }
            Effect::Limiter { .. } => State::Limiter { gain: 1.0 },
            Effect::Bitcrusher { .. } => State::Crush { held: (0.0, 0.0), n: 0 },
            // Processed in blocks by the renderer through the plugin pool.
            Effect::Plugin { .. } => State::Distortion,
        };
        let mut fx = FxUnit { e: e.clone(), sr, st };
        fx.update(e, tempo);
        fx
    }

    /// New parameters, same state (delay lines, envelopes). A different effect type rebuilds.
    pub fn update(&mut self, e: &Effect, tempo: f32) {
        if discriminant(e) != discriminant(&self.e) {
            *self = FxUnit::new(e, self.sr, tempo);
            return;
        }
        let sr = self.sr;
        match (e, &mut self.st) {
            (Effect::Eq { low_db, mid_db, high_db }, State::Eq(bands)) => {
                for side in bands.iter_mut() {
                    for (b, n) in side.iter_mut().zip(eq_bands(*low_db, *mid_db, *high_db, sr)) {
                        b.set(n);
                    }
                }
            }
            (Effect::Compressor { attack_ms, release_ms, .. }, State::Comp { att, rel, .. }) => {
                *att = coef(*attack_ms, sr);
                *rel = coef(*release_ms, sr);
            }
            (Effect::Delay { time_beats, .. }, State::Delay { buf, len, .. }) => {
                // ponytail: delay capped at 4 s; enlarge MAX_DELAY_S if slow tempos need longer echoes.
                *len = ((time_beats * 60.0 / tempo * sr) as usize).clamp(1, buf[0].len() - 1);
            }
            (Effect::Filter { mode, cutoff, resonance }, State::Filter(f)) => {
                for b in f.iter_mut() {
                    b.set(filt(*mode, *cutoff, *resonance, sr));
                }
            }
            _ => {}
        }
        self.e = e.clone();
    }

    /// The plugin instance this unit stands for, if it is an external plugin.
    pub fn plugin_id(&self) -> Option<u32> {
        match self.e {
            Effect::Plugin { id, .. } => Some(id),
            _ => None,
        }
    }

    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        match (&self.e, &mut self.st) {
            (_, State::Eq(b)) => {
                let mut o = [l, r];
                for (x, side) in o.iter_mut().zip(b.iter_mut()) {
                    for band in side.iter_mut() {
                        *x = band.process(*x);
                    }
                }
                (o[0], o[1])
            }
            (Effect::Compressor { threshold_db, ratio, .. }, State::Comp { env, att, rel }) => {
                let x = l.abs().max(r.abs());
                let c = if x > *env { *att } else { *rel };
                *env = x + c * (*env - x);
                let over = lin_to_db(*env) - threshold_db;
                let g = if over > 0.0 { db_to_lin(-over * (1.0 - 1.0 / ratio)) } else { 1.0 };
                (l * g, r * g)
            }
            (Effect::Reverb { size, mix }, State::Reverb(rv)) => {
                let m = (l + r) * 0.5;
                let wl = rv.process(m, 0, *size);
                let wr = rv.process(m, 1, *size);
                (l * (1.0 - mix) + wl * mix * 3.0, r * (1.0 - mix) + wr * mix * 3.0)
            }
            (Effect::Delay { feedback, mix, .. }, State::Delay { buf, i, len }) => {
                let n = buf[0].len();
                let j = (*i + n - *len) % n;
                let (dl, dr) = (buf[0][j], buf[1][j]);
                buf[0][*i] = l + dl * feedback;
                buf[1][*i] = r + dr * feedback;
                *i = (*i + 1) % n;
                (l * (1.0 - mix) + dl * mix, r * (1.0 - mix) + dr * mix)
            }
            (Effect::Distortion { drive, mix }, State::Distortion) => {
                let k = 1.0 + drive * 20.0;
                let d = |x: f32| (x * k).tanh() / k.tanh();
                (l * (1.0 - mix) + d(l) * mix, r * (1.0 - mix) + d(r) * mix)
            }
            (_, State::Filter(f)) => (f[0].process(l), f[1].process(r)),
            (Effect::Chorus { rate, depth, mix }, State::Chorus { buf, i, phase }) => {
                let n = buf[0].len();
                buf[0][*i] = l;
                buf[1][*i] = r;
                let sr = self.sr;
                let mut tap = |side: usize, off: f32| {
                    let lfo = 0.5 + 0.5 * (*phase + off).sin();
                    let d = (CHORUS_BASE_S + CHORUS_DEPTH_S * depth * lfo) * sr;
                    let pos = (*i as f32 - d).rem_euclid(n as f32);
                    let (a, f) = (pos as usize % n, pos.fract());
                    buf[side][a] * (1.0 - f) + buf[side][(a + 1) % n] * f
                };
                let (wl, wr) = (tap(0, 0.0), tap(1, std::f32::consts::FRAC_PI_2));
                *i = (*i + 1) % n;
                *phase = (*phase + std::f32::consts::TAU * rate / sr) % std::f32::consts::TAU;
                (l * (1.0 - mix) + wl * mix, r * (1.0 - mix) + wr * mix)
            }
            (Effect::Limiter { ceiling_db, release_ms, gain_db }, State::Limiter { gain }) => {
                let c = db_to_lin(*ceiling_db);
                let g = db_to_lin(*gain_db);
                let (l, r) = (l * g, r * g);
                let peak = l.abs().max(r.abs());
                let target = if peak > c { c / peak } else { 1.0 };
                // Instant attack (never over the ceiling), exponential release back to unity.
                *gain = if target < *gain { target } else { target + coef(*release_ms, self.sr) * (*gain - target) };
                (l * *gain, r * *gain)
            }
            (Effect::Bitcrusher { bits, downsample, mix }, State::Crush { held, n }) => {
                if *n == 0 {
                    let lv = 2f32.powf(bits.clamp(1.0, 16.0) - 1.0);
                    let q = |x: f32| (x * lv).round() / lv;
                    *held = (q(l), q(r));
                }
                *n = (*n + 1) % (downsample.round().max(1.0) as usize);
                (l * (1.0 - mix) + held.0 * mix, r * (1.0 - mix) + held.1 * mix)
            }
            _ => (l, r),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Effect, FilterMode};

    const SR: f32 = 44100.0;

    fn all() -> Vec<Effect> {
        vec![
            Effect::Eq { low_db: 6.0, mid_db: -3.0, high_db: 4.0 },
            Effect::Compressor { threshold_db: -20.0, ratio: 4.0, attack_ms: 5.0, release_ms: 100.0 },
            Effect::Reverb { size: 0.8, mix: 0.4 },
            Effect::Delay { time_beats: 0.5, feedback: 0.6, mix: 0.4 },
            Effect::Distortion { drive: 0.9, mix: 1.0 },
            Effect::Filter { mode: FilterMode::LowPass, cutoff: 800.0, resonance: 0.9 },
            Effect::Filter { mode: FilterMode::HighPass, cutoff: 800.0, resonance: 0.5 },
            Effect::Filter { mode: FilterMode::BandPass, cutoff: 800.0, resonance: 0.5 },
            Effect::Chorus { rate: 5.0, depth: 1.0, mix: 1.0 },
            Effect::Limiter { ceiling_db: -12.0, release_ms: 50.0, gain_db: 0.0 },
            Effect::Bitcrusher { bits: 2.0, downsample: 32.0, mix: 1.0 },
        ]
    }

    fn sine(i: usize) -> f32 {
        (i as f32 * 440.0 * std::f32::consts::TAU / SR).sin()
    }

    #[test]
    fn limiter_gain_makes_a_quiet_mix_louder_under_the_ceiling() {
        let mut fx = FxUnit::new(&Effect::Limiter { ceiling_db: -1.0, release_ms: 50.0, gain_db: 6.0 }, SR, 120.0);
        let c = db_to_lin(-1.0);
        let out: Vec<f32> = (0..44100).map(|i| fx.process(sine(i) * 0.25, sine(i) * 0.25).0).collect();
        let peak = out.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.25 * db_to_lin(6.0)).abs() < 0.01, "6 dB más fuerte: {peak}");
        let loud: Vec<f32> = (0..44100).map(|i| fx.process(sine(i) * 0.8, sine(i) * 0.8).0).collect();
        assert!(loud.iter().all(|v| v.abs() <= c + 1e-4), "nunca pasa del techo");
    }

    #[test]
    fn limiter_holds_the_ceiling() {
        let mut fx = FxUnit::new(&Effect::Limiter { ceiling_db: -6.0, release_ms: 50.0, gain_db: 0.0 }, SR, 120.0);
        let c = db_to_lin(-6.0);
        for i in 0..44100 {
            let (l, r) = fx.process(sine(i) * 2.0, sine(i) * 2.0);
            assert!(l.abs() <= c + 1e-4 && r.abs() <= c + 1e-4, "{i}: {l}");
        }
    }

    #[test]
    fn bitcrusher_quantizes_and_holds() {
        let mut fx = FxUnit::new(&Effect::Bitcrusher { bits: 2.0, downsample: 4.0, mix: 1.0 }, SR, 120.0);
        let out: Vec<f32> = (0..400).map(|i| fx.process(sine(i) * 0.9, 0.0).0).collect();
        assert!(out.iter().all(|v| [-1.0, -0.5, 0.0, 0.5, 1.0].iter().any(|q| (v - q).abs() < 1e-6)), "{:?}", &out[..8]);
        assert!(out.chunks(4).all(|c| c.iter().all(|v| *v == c[0])));
    }

    #[test]
    fn chorus_changes_the_signal_but_keeps_its_level() {
        let mut fx = FxUnit::new(&Effect::Chorus { rate: 1.0, depth: 0.5, mix: 0.5 }, SR, 120.0);
        let x: Vec<f32> = (0..44100).map(|i| sine(i) * 0.5).collect();
        let y: Vec<f32> = x.iter().map(|v| fx.process(*v, *v).0).collect();
        assert!(x.iter().zip(&y).skip(2000).any(|(a, b)| (a - b).abs() > 0.05));
        assert!((rms(&y[2000..]) / rms(&x[2000..])) > 0.5);
    }

    #[test]
    fn effects_stay_finite_on_impulse_and_silence() {
        for e in all() {
            let mut fx = FxUnit::new(&e, SR, 120.0);
            for i in 0..(2.0 * SR) as usize {
                let x = if i == 0 { 1.0 } else { 0.0 };
                let (l, r) = fx.process(x, x);
                assert!(l.is_finite() && r.is_finite(), "{e:?}");
            }
        }
    }

    #[test]
    fn eq_zero_db_is_transparent() {
        let mut fx = FxUnit::new(&Effect::Eq { low_db: 0.0, mid_db: 0.0, high_db: 0.0 }, SR, 120.0);
        for i in 0..4410 {
            let x = (i as f32 * 0.05).sin() * 0.5;
            let (l, _) = fx.process(x, x);
            if i > 100 {
                assert!((l - x).abs() < 1e-3, "{i}: {l} vs {x}");
            }
        }
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn compressor_reduces_loud_signal() {
        let mut fx = FxUnit::new(&Effect::Compressor { threshold_db: -20.0, ratio: 4.0, attack_ms: 5.0, release_ms: 100.0 }, SR, 120.0);
        let input: Vec<f32> = (0..44100).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / SR).sin()).collect();
        let out: Vec<f32> = input.iter().map(|&x| fx.process(x, x).0).collect();
        let drop = super::super::lin_to_db(rms(&input[22050..])) - super::super::lin_to_db(rms(&out[22050..]));
        assert!(drop > 6.0, "{drop}");
    }

    #[test]
    fn delay_echo_at_time() {
        let mut fx = FxUnit::new(&Effect::Delay { time_beats: 0.5, feedback: 0.0, mix: 1.0 }, SR, 120.0);
        let out: Vec<f32> = (0..44100).map(|i| fx.process(if i == 0 { 1.0 } else { 0.0 }, 0.0).0).collect();
        let echo = out.iter().enumerate().skip(10).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        let expected = (0.25 * SR) as usize; // half a beat at 120 bpm
        assert!((echo as i64 - expected as i64).abs() <= 44, "{echo} vs {expected}");
    }

    #[test]
    fn update_keeps_delay_tail() {
        let e = Effect::Delay { time_beats: 0.5, feedback: 0.5, mix: 0.5 };
        let mut fx = FxUnit::new(&e, SR, 120.0);
        fx.process(1.0, 1.0);
        for _ in 0..1000 {
            fx.process(0.0, 0.0);
        }
        fx.update(&Effect::Delay { time_beats: 0.5, feedback: 0.5, mix: 0.8 }, 120.0);
        let tail: f32 = (0..44100).map(|_| fx.process(0.0, 0.0).0.abs()).sum();
        assert!(tail > 0.1, "{tail}");
    }
}
