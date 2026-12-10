//! Stem separation with Demucs, run from one Python environment shared by every song
//! (it weighs ~3 GB, too much to install per project folder).

use std::path::{Path, PathBuf};
use std::process::Command;

pub const STEMS: [&str; 4] = ["drums", "bass", "other", "vocals"];
const MODEL: &str = "htdemucs";

/// In local (not roaming) app data: it is big and machine-specific.
pub fn venv() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("estudio").join("demucs")
}

fn python() -> PathBuf {
    venv().join("Scripts").join("python.exe")
}

/// Where Demucs leaves the stems of `song` inside a project's `samples/`.
pub fn out_paths(song: &Path, samples: &Path) -> Vec<PathBuf> {
    let name = song.file_stem().unwrap_or_default();
    STEMS.iter().map(|s| samples.join("stems").join(MODEL).join(name).join(format!("{s}.wav"))).collect()
}

fn run(cmd: &mut Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing over the app
    }
    let out = cmd.output().map_err(|e| format!("no se pudo ejecutar {:?}: {e}", cmd.get_program()))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let tail: Vec<&str> = err.lines().rev().take(6).collect();
    Err(format!("{:?} falló: {}", cmd.get_program(), tail.into_iter().rev().collect::<Vec<_>>().join("\n")))
}

/// Creates the shared environment the first time (downloads PyTorch + Demucs; takes minutes).
pub fn setup() -> Result<(), String> {
    let py = python();
    if py.exists() && run(Command::new(&py).args(["-c", "import demucs, soundfile"])).is_ok() {
        return Ok(());
    }
    run(Command::new("python").arg("-m").arg("venv").arg(venv())).map_err(|e| format!("hace falta Python 3 en el PATH: {e}"))?;
    let pip = |args: &[&str]| run(Command::new(&py).args(["-m", "pip", "install", "-q"]).args(args));
    // With an NVIDIA card, the CUDA build makes separation ~20× faster.
    if run(&mut Command::new("nvidia-smi")).is_ok() {
        pip(&["torch==2.7.1", "torchaudio==2.7.1", "--index-url", "https://download.pytorch.org/whl/cu128"])?;
    } else {
        pip(&["torch==2.7.1", "torchaudio==2.7.1"])?;
    }
    // Keep the pins here too: demucs alone would replace the CUDA build with the newest CPU one.
    pip(&["demucs", "soundfile", "torch==2.7.1", "torchaudio==2.7.1"])
}

/// Splits `song` into drums, bass, other and vocals WAVs under `samples/stems/`.
pub fn separate(song: &Path, samples: &Path) -> Result<Vec<PathBuf>, String> {
    if !song.is_file() {
        return Err(format!("no existe {}", song.display()));
    }
    let outs = out_paths(song, samples);
    if outs.iter().all(|p| p.is_file()) {
        return Ok(outs);
    }
    setup()?;
    run(Command::new(python())
        .args(["-m", "demucs", "-n", MODEL, "--filename", "{track}/{stem}.{ext}", "-o"])
        .arg(samples.join("stems"))
        .arg(song))?;
    match outs.iter().find(|p| !p.is_file()) {
        Some(p) => Err(format!("Demucs no generó {}", p.display())),
        None => Ok(outs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_land_in_the_project_samples() {
        let outs = out_paths(Path::new("C:/musica/Mi canción.mp3"), Path::new("C:/beat/samples"));
        assert_eq!(outs.len(), 4);
        assert_eq!(outs[3], Path::new("C:/beat/samples/stems/htdemucs/Mi canción/vocals.wav"));
    }

    #[test]
    fn missing_song_is_reported() {
        let e = separate(Path::new("C:/no/existe.mp3"), Path::new("C:/beat/samples")).unwrap_err();
        assert!(e.contains("no existe"), "{e}");
    }

    /// Needs the Demucs environment (downloads ~3 GB the first time).
    #[test]
    #[ignore]
    fn separates_a_real_file() {
        let dir = std::env::temp_dir().join("estudio-stems-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let song = dir.join("tono.wav");
        let mut w = hound::WavWriter::create(&song, hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int }).unwrap();
        for i in 0..44100 * 4 {
            let v = ((i as f32 * 220.0 * std::f32::consts::TAU / 44100.0).sin() * 8000.0) as i16;
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
        let outs = separate(&song, &dir.join("samples")).unwrap();
        assert!(outs.iter().all(|p| p.is_file()));
    }
}
