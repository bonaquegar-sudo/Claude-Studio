//! Tempo and key detection for imported songs.

use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
pub struct Key {
    /// Pitch class 0 = C … 11 = B.
    pub tonic: u8,
    pub minor: bool,
    /// "La menor", "Do mayor"…
    pub name: String,
}

/// Tempo, key and length of an audio file, for `analyze_audio`.
pub fn analyze_file(path: &std::path::Path) -> Result<serde_json::Value, String> {
    let s = crate::dsp::sampler::decode_file(path)?;
    let tempo = bpm(&s.data, s.sr);
    Ok(serde_json::json!({
        "bpm": tempo,
        "first_beat_s": first_beat(&s.data, s.sr, tempo),
        "key": key(&s.data, s.sr),
        "duration_s": s.data.len() as f32 / s.sr as f32,
    }))
}

const HOP: usize = 256;

/// Tempo in BPM (70–180) from the autocorrelation of an energy-onset envelope.
/// Onset strength per hop: rises of log energy. Entry i is the rise into hop i + 1.
fn onsets(x: &[f32]) -> Vec<f32> {
    let env: Vec<f32> = x.chunks(HOP).map(|c| (1.0 + 100.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).ln()).collect();
    env.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect()
}

pub fn bpm(x: &[f32], sr: u32) -> f32 {
    let mut onset = onsets(x);
    let mean = onset.iter().sum::<f32>() / onset.len().max(1) as f32;
    onset.iter_mut().for_each(|v| *v -= mean);
    let rate = sr as f32 / HOP as f32;
    let max_lag = ((60.0 * rate / 70.0) * 4.0) as usize + 2;
    let r: Vec<f32> = (0..max_lag.min(onset.len())).map(|l| onset.iter().zip(&onset[l..]).map(|(a, b)| a * b).sum()).collect();
    let at = |lag: f32| -> f32 {
        let i = lag as usize;
        if i + 1 >= r.len() { return 0.0 }
        let f = lag - i as f32;
        r[i] * (1.0 - f) + r[i + 1] * f
    };
    // Each candidate scores its first four beat multiples, so the octave with the most support wins.
    let score = |b: f32| (1..=4).map(|k| at(k as f32 * 60.0 * rate / b) / k as f32).sum::<f32>();
    let best = |lo: f32, hi: f32, step: f32| {
        let n = ((hi - lo) / step) as usize;
        (0..=n).map(|i| lo + i as f32 * step).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(120.0)
    };
    let coarse = best(70.0, 180.0, 0.5);
    let fine = best(coarse - 0.5, coarse + 0.5, 0.01);
    (fine * 10.0).round() / 10.0
}

/// Seconds to the first beat: the phase where onsets line up best with a `bpm` grid.
pub fn first_beat(x: &[f32], sr: u32, bpm: f32) -> f32 {
    let onset = onsets(x);
    let period = 60.0 * sr as f32 / HOP as f32 / bpm.max(1.0);
    let score = |ph: usize| (0..).map(|k| (ph as f32 + k as f32 * period).round() as usize).take_while(|&i| i < onset.len()).map(|i| onset[i]).sum::<f32>();
    let ph = (0..period.ceil() as usize).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(0);
    (ph + 1) as f32 * HOP as f32 / sr as f32
}

const NAMES: [&str; 12] = ["Do", "Do#", "Re", "Mib", "Mi", "Fa", "Fa#", "Sol", "Lab", "La", "Sib", "Si"];
// Krumhansl–Kessler key profiles.
const MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

/// Key from a chromagram correlated against the major and minor profiles.
pub fn key(x: &[f32], sr: u32) -> Key {
    const N: usize = 8192;
    let fft = rustfft::FftPlanner::<f32>::new().plan_fft_forward(N);
    let pc: Vec<Option<usize>> = (0..N / 2)
        .map(|b| {
            let f = b as f32 * sr as f32 / N as f32;
            (55.0..5000.0).contains(&f).then(|| ((12.0 * (f / 440.0).log2()).round() as i32 + 69).rem_euclid(12) as usize)
        })
        .collect();
    let mut chroma = [0f32; 12];
    let mut buf = vec![rustfft::num_complex::Complex32::default(); N];
    for frame in x.chunks_exact(N) {
        for (i, (c, v)) in buf.iter_mut().zip(frame).enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            *c = rustfft::num_complex::Complex32::new(v * w, 0.0);
        }
        fft.process(&mut buf);
        for (b, p) in pc.iter().enumerate() {
            if let Some(p) = p {
                chroma[*p] += buf[b].norm();
            }
        }
    }
    let corr = |prof: &[f32; 12], t: usize| {
        let (mc, mp) = (chroma.iter().sum::<f32>() / 12.0, prof.iter().sum::<f32>() / 12.0);
        let (mut num, mut dc, mut dp) = (0.0, 0.0, 0.0);
        for i in 0..12 {
            let (c, p) = (chroma[(i + t) % 12] - mc, prof[i] - mp);
            num += c * p;
            dc += c * c;
            dp += p * p;
        }
        num / (dc * dp).sqrt().max(1e-9)
    };
    let (t, minor) = (0..12).flat_map(|t| [(t, false), (t, true)]).max_by(|a, b| {
        let s = |(t, m): (usize, bool)| corr(if m { &MINOR } else { &MAJOR }, t);
        s(*a).total_cmp(&s(*b))
    }).unwrap();
    Key { tonic: t as u8, minor, name: format!("{} {}", NAMES[t], if minor { "menor" } else { "mayor" }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: u32 = 44100;

    /// A decaying noise-ish click every beat, plus quieter off-beat hats.
    fn clicks(bpm: f32, secs: f32) -> Vec<f32> {
        let n = (secs * SR as f32) as usize;
        let beat = 60.0 / bpm * SR as f32;
        let mut x = vec![0.0; n];
        let mut seed = 1u32;
        for (i, s) in x.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 9) as f32 / (1u32 << 23) as f32 * 2.0 - 1.0;
            let t = i as f32 % beat;
            let half = (i as f32 + beat / 2.0) % beat;
            *s = noise * (0.9 * (-t / 800.0).exp() + 0.2 * (-half / 300.0).exp());
        }
        x
    }

    /// Chords as sine tones with a few harmonics, one per bar of 2 s.
    fn chords(ch: &[&[u8]]) -> Vec<f32> {
        let per = 2 * SR as usize;
        let mut x = vec![0.0; per * ch.len() * 2];
        for (i, s) in x.iter_mut().enumerate() {
            let t = i as f32 / SR as f32;
            for &m in ch[(i / per) % ch.len()] {
                let f = 440.0 * 2f32.powf((m as f32 - 69.0) / 12.0);
                for h in 1..4 {
                    *s += (TAU * f * h as f32 * t).sin() * 0.1 / h as f32;
                }
            }
        }
        x
    }

    #[test]
    fn detects_tempo_of_a_click_track() {
        for want in [90.0, 128.0, 140.0] {
            let got = bpm(&clicks(want, 20.0), SR);
            assert!((got - want).abs() < 1.0, "quería {want}, salió {got}");
        }
    }

    #[test]
    fn finds_the_first_beat() {
        let mut x = vec![0.0; (0.3 * SR as f32) as usize];
        x.extend(clicks(120.0, 10.0));
        let t = first_beat(&x, SR, 120.0);
        assert!((t - 0.3).abs() < 0.02, "salió {t}");
    }

    #[test]
    fn detects_minor_and_major_keys() {
        // Am – Dm – Em – Am
        let k = key(&chords(&[&[57, 60, 64], &[50, 53, 57], &[52, 55, 59], &[57, 60, 64]]), SR);
        assert_eq!((k.tonic, k.minor, k.name.as_str()), (9, true, "La menor"));
        // C – F – G – C
        let k = key(&chords(&[&[48, 52, 55], &[53, 57, 60], &[55, 59, 62], &[48, 52, 55]]), SR);
        assert_eq!((k.tonic, k.minor, k.name.as_str()), (0, false, "Do mayor"));
    }
}

