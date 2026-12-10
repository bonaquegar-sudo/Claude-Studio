use crate::dsp::{lin_to_db, sampler::SampleCache};
use crate::project::{Project, PPQ, STEP};
use crate::plugins::Instances;
use crate::render::{Meter, PlayMode, Renderer};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

pub const EXPORT_SR: u32 = 44100;
const TAIL_S: u32 = 2;
const DB_FLOOR: f32 = -120.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Wav,
    Mp3,
    Mp4,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Format> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "wav" => Some(Format::Wav),
            "mp3" => Some(Format::Mp3),
            "mp4" => Some(Format::Mp4),
            _ => None,
        }
    }
}

fn length_ticks(p: &Project, mode: PlayMode) -> u32 {
    match mode {
        PlayMode::Song => p.song_len_ticks(),
        PlayMode::Pattern { id } => p.pattern(id).map_or(0, |pt| pt.length_steps * STEP),
    }
}

/// `pl`: plugin instances made for this render (on the UI thread: plugins must be created there).
fn run(p: &Project, s: Arc<SampleCache>, pl: Instances, mode: PlayMode, sr: u32) -> (Vec<f32>, Vec<Meter>) {
    let mut r = Renderer::new(sr);
    r.set_project(Arc::new(p.clone()), s);
    r.set_plugins(pl);
    r.set_mode(mode);
    r.play();
    let secs = length_ticks(p, mode) as f64 / PPQ as f64 * 60.0 / p.tempo as f64;
    let frames = (secs * sr as f64).round() as usize + (TAIL_S * sr) as usize;
    let mut out = vec![0.0; frames * 2];
    for chunk in out.chunks_mut(4096) {
        r.process(chunk);
        if !matches!(mode, PlayMode::Song) && r.tick() >= length_ticks(p, mode) as f64 {
            r.stop();
        }
    }
    let m = r.meters();
    (out, m)
}

/// Interleaved stereo: the song (or one loop of the pattern) plus a 2 s tail.
pub fn render_offline(p: &Project, s: Arc<SampleCache>, pl: Instances, mode: PlayMode, sr: u32) -> Vec<f32> {
    run(p, s, pl, mode, sr).0
}

fn write_wav(path: &Path, data: &[f32]) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 2, sample_rate: EXPORT_SR, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let err = |e: hound::Error| format!("no se pudo escribir {}: {e}", path.display());
    let mut w = hound::WavWriter::create(path, spec).map_err(err)?;
    for &x in data {
        w.write_sample((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32).map_err(err)?;
    }
    w.finalize().map_err(err)
}

fn ffmpeg(bin: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .map_err(|_| format!("No se encontró ffmpeg en {}. Configúralo en Ajustes.", bin.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(format!("ffmpeg falló: {}", e.lines().rev().take(3).collect::<Vec<_>>().join(" | ")))
    }
}

pub fn export(p: &Project, s: Arc<SampleCache>, pl: Instances, mode: PlayMode, path: &Path, fmt: Format, ffmpeg_bin: &Path) -> Result<(), String> {
    let data = render_offline(p, s, pl, mode, EXPORT_SR);
    if fmt == Format::Wav {
        return write_wav(path, &data);
    }
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("estudio-export-{}-{n}.wav", std::process::id()));
    write_wav(&tmp, &data)?;
    let (t, o) = (tmp.to_string_lossy().to_string(), path.to_string_lossy().to_string());
    let r = match fmt {
        Format::Mp3 => ffmpeg(ffmpeg_bin, &["-y", "-i", &t, "-codec:a", "libmp3lame", "-b:a", "320k", &o]),
        Format::Mp4 => ffmpeg(
            ffmpeg_bin,
            &[
                "-y", "-f", "lavfi", "-i", "color=c=0x1e2226:s=1280x720:r=30", "-i", &t,
                "-filter_complex", "[1:a]showwaves=s=1280x720:mode=cline:colors=0x3dd6a8[w];[0:v][w]overlay=format=auto",
                "-shortest", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "320k", &o,
            ],
        ),
        Format::Wav => unreachable!(),
    };
    let _ = std::fs::remove_file(&tmp);
    r
}

#[derive(Clone, Debug, Serialize)]
pub struct TrackLevels {
    pub track: usize,
    pub name: String,
    pub peak_db: f32,
    pub rms_db: f32,
}

fn db(x: f32) -> f32 {
    if x <= 0.0 { DB_FLOOR } else { lin_to_db(x).max(DB_FLOOR) }
}

/// Peak and RMS of every mixer track over the whole render (index 0 = master).
pub fn analyze_mix(p: &Project, s: Arc<SampleCache>, pl: Instances, mode: PlayMode) -> Vec<TrackLevels> {
    let (_, meters) = run(p, s, pl, mode, EXPORT_SR);
    meters
        .iter()
        .zip(&p.mixer)
        .enumerate()
        .map(|(track, (m, t))| TrackLevels { track, name: t.name.clone(), peak_db: db(m.peak), rms_db: db(m.rms) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::*;

    fn song() -> Project {
        let mut p = Project::new_default();
        p.tempo = 120.0;
        let (pat, kick) = (p.patterns[0].id, p.channels[0].id);
        p.patterns[0].notes = vec![Note { channel: kick, start: 0, len: STEP, key: 60, velocity: 1.0 }];
        p.clips.push(Clip { id: 100, track: 0, start: 0, len: 16 * STEP, source: ClipSource::Pattern { pattern: pat } });
        p
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("estudio-tests");
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn wav_roundtrip_length() {
        let path = tmp("a.wav");
        export(&song(), Arc::default(), Default::default(), PlayMode::Song, &path, Format::Wav, Path::new("ffmpeg")).unwrap();
        let r = hound::WavReader::open(&path).unwrap();
        assert_eq!(r.spec().channels, 2);
        assert_eq!(r.spec().sample_rate, EXPORT_SR);
        assert!(r.duration() >= 88200, "{}", r.duration()); // 2 s song
    }

    #[test]
    fn mp3_without_ffmpeg_errors() {
        let e = export(&song(), Arc::default(), Default::default(), PlayMode::Song, &tmp("b.mp3"), Format::Mp3, Path::new("no_existe.exe")).unwrap_err();
        assert!(e.contains("ffmpeg"), "{e}");
    }

    #[test]
    #[ignore = "needs ffmpeg on PATH"]
    fn mp3_and_mp4_export() {
        for (name, fmt) in [("c.mp3", Format::Mp3), ("c.mp4", Format::Mp4)] {
            let path = tmp(name);
            let _ = std::fs::remove_file(&path);
            export(&song(), Arc::default(), Default::default(), PlayMode::Song, &path, fmt, Path::new("ffmpeg")).unwrap();
            assert!(std::fs::metadata(&path).unwrap().len() > 1024, "{name}");
        }
    }

    #[test]
    fn analyze_mix_reports_master_and_silent_tracks() {
        let lv = analyze_mix(&song(), Arc::default(), Default::default(), PlayMode::Song);
        assert_eq!(lv.len(), 9);
        assert!(lv[0].peak_db > -30.0, "{}", lv[0].peak_db);
        assert_eq!(lv[3].peak_db, -120.0);
        assert_eq!(lv[0].name, "Master");
    }

    #[test]
    fn pattern_mode_renders_one_loop_plus_tail() {
        let p = song();
        let id = p.patterns[0].id;
        let frames = render_offline(&p, Arc::default(), Default::default(), PlayMode::Pattern { id }, EXPORT_SR).len() / 2;
        assert_eq!(frames, 88200 + 2 * EXPORT_SR as usize);
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use crate::project::*;

    /// Needs a real VST3 instrument: ESTUDIO_TEST_VST3=C:/.../Dexed.vst3
    #[test]
    #[ignore]
    fn vst3_instrument_sounds_in_export() {
        let path = std::env::var("ESTUDIO_TEST_VST3").expect("ESTUDIO_TEST_VST3");
        let mut p = Project::new_default();
        let id = p.channels[0].id;
        p.channels[0].instrument = Instrument::Plugin { path: path.into(), params: Default::default(), state: None };
        let pat = p.patterns[0].id;
        p.patterns[0].notes = vec![Note { channel: id, key: 60, start: 0, len: 96 * 2, velocity: 0.9 }, Note { channel: id, key: 64, start: 96 * 2, len: 96 * 2, velocity: 0.9 }];
        let mut pool = crate::plugins::PluginPool::default();
        assert!(pool.sync(&p, EXPORT_SR as f64).is_empty());
        let x = render_offline(&p, Arc::default(), pool.instances(), PlayMode::Pattern { id: pat }, EXPORT_SR);
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak > 0.01, "el plugin no sonó (pico {peak})");
    }

    /// Needs a real VST3 effect: ESTUDIO_TEST_VST3_FX=C:/.../Effect.vst3
    #[test]
    #[ignore]
    fn vst3_effect_processes_a_track() {
        let path = std::env::var("ESTUDIO_TEST_VST3_FX").expect("ESTUDIO_TEST_VST3_FX");
        let mut p = Project::new_default();
        let (id, pat) = (p.channels[4].id, p.patterns[0].id); // Synth on mixer track 5
        p.patterns[0].notes = vec![Note { channel: id, key: 60, start: 0, len: 96 * 4, velocity: 0.9 }];
        crate::command::apply(&mut p, crate::command::Command::AddEffect { track: 5, effect: Effect::Plugin { id: 0, path: path.clone().into(), params: Default::default(), state: None } }).unwrap();
        let mut pool = crate::plugins::PluginPool::default();
        assert!(pool.sync(&p, EXPORT_SR as f64).is_empty());
        let Effect::Plugin { id: fx, .. } = p.mixer[5].effects[0] else { panic!() };
        let info = crate::plugins::describe(&pool.get(fx).unwrap().lock().unwrap());
        println!("{info}");
        assert!(!info["params"].as_array().unwrap().is_empty());
        let x = render_offline(&p, Arc::default(), pool.instances(), PlayMode::Pattern { id: pat }, EXPORT_SR);
        assert!(x.iter().all(|v| v.is_finite()));
        assert!(x.iter().fold(0f32, |m, v| m.max(v.abs())) > 0.01, "silencio tras el efecto");
    }

    #[test]
    fn track_volume_automation_fades_in() {
        let mut p = Project::new_default();
        let (pat, synth) = (p.patterns[0].id, p.channels[4].id);
        p.patterns[0].notes = vec![Note { channel: synth, key: 60, start: 0, len: 16 * STEP, velocity: 1.0 }];
        let len = p.patterns[0].length_steps * STEP;
        p.automation.push(Automation { target: AutoTarget::TrackVolume { track: 5 }, points: vec![AutoPoint { tick: 0, value: 0.0 }, AutoPoint { tick: len, value: 1.0 }] });
        let x = render_offline(&p, Arc::default(), Default::default(), PlayMode::Pattern { id: pat }, EXPORT_SR);
        let q = x.len() / 2 / 4 * 2;
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        assert!(rms(&x[..q / 2]) * 4.0 < rms(&x[q * 3 / 2..q * 2]), "{} vs {}", rms(&x[..q / 2]), rms(&x[q * 3 / 2..q * 2]));
    }
    #[test]
    fn filter_cutoff_automation_opens_the_sound() {
        let mut p = Project::new_default();
        let (pat, synth) = (p.patterns[0].id, p.channels[4].id);
        p.patterns[0].notes = vec![Note { channel: synth, key: 72, start: 0, len: 16 * STEP, velocity: 1.0 }];
        let len = p.patterns[0].length_steps * STEP;
        crate::command::apply(&mut p, crate::command::Command::AddEffect { track: 5, effect: Effect::Filter { mode: FilterMode::LowPass, cutoff: 20000.0, resonance: 0.0 } }).unwrap();
        let pts = vec![AutoPoint { tick: 0, value: 40.0 }, AutoPoint { tick: len / 2, value: 40.0 }, AutoPoint { tick: len / 2 + 1, value: 18000.0 }];
        crate::command::apply(&mut p, crate::command::Command::SetAutomation { target: AutoTarget::Effect { track: 5, index: 0, param: "cutoff".into() }, points: pts }).unwrap();
        let x = render_offline(&p, Arc::default(), Default::default(), PlayMode::Pattern { id: pat }, EXPORT_SR);
        let q = x.len() / 2 / 4 * 2;
        let rms = |s: &[f32]| (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        assert!(rms(&x[q / 4..q]) * 4.0 < rms(&x[q * 3 / 2..q * 2]), "{} vs {}", rms(&x[q / 4..q]), rms(&x[q * 3 / 2..q * 2]));
    }
}
