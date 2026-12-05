use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// The personal touch: mint instead of FL orange.
    pub accent: [u8; 3],
    pub background: [u8; 3],
    pub ui_scale: f32,
    pub font_size: f32,
    pub audio_device: Option<String>,
    pub buffer_size: u32,
    pub default_bpm: f32,
    /// 0 = off.
    pub autosave_minutes: u32,
    pub sample_dirs: Vec<PathBuf>,
    pub ffmpeg_path: PathBuf,
    pub port: u16,
    pub undo_limit: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            accent: [0x3d, 0xd6, 0xa8],
            background: [0x2b, 0x30, 0x34],
            ui_scale: 1.0,
            font_size: 13.0,
            audio_device: None,
            buffer_size: 512,
            default_bpm: 140.0,
            autosave_minutes: 5,
            sample_dirs: vec![],
            ffmpeg_path: "ffmpeg".into(),
            port: 47800,
            undo_limit: 100,
        }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("estudio")
}

impl Settings {
    pub fn path() -> PathBuf {
        config_dir().join("settings.json")
    }
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }
    /// Missing or corrupt file → defaults; missing fields → their defaults.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_corrupt_file_gives_defaults() {
        let path = std::env::temp_dir().join("estudio-settings-corrupt.json");
        std::fs::write(&path, "{oops").unwrap();
        let s = Settings::load_from(&path);
        assert_eq!(s.port, 47800);
        assert_eq!(s.accent, [0x3d, 0xd6, 0xa8]);
    }

    #[test]
    fn settings_roundtrip_and_partial_files() {
        let path = std::env::temp_dir().join("estudio-settings-partial.json");
        std::fs::write(&path, r#"{"port": 50000}"#).unwrap();
        let s = Settings::load_from(&path);
        assert_eq!(s.port, 50000);
        assert_eq!(s.default_bpm, 140.0);
        let path2 = std::env::temp_dir().join("estudio-settings-rt.json");
        s.save_to(&path2).unwrap();
        assert_eq!(Settings::load_from(&path2).port, 50000);
    }
}
