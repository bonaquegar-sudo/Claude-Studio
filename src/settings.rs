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
    /// Extra folders with .vst3 plugins (the project's plugins/ and the system VST3 folder are always scanned).
    #[serde(default)]
    pub plugin_dirs: Vec<PathBuf>,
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
            plugin_dirs: vec![],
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
    /// Settings with the fields of `patch` replaced. Unknown fields or wrong types are an error.
    pub fn patched(&self, patch: &serde_json::Value) -> Result<Settings, String> {
        let mut v = serde_json::to_value(self).unwrap();
        let obj = patch.as_object().ok_or("los ajustes deben ser un objeto")?;
        for (k, val) in obj {
            if k == "theme" {
                let name = val.as_str().unwrap_or_default();
                let (_, acc, bg) = crate::ui::theme::THEMES.iter().find(|t| t.0.eq_ignore_ascii_case(name)).ok_or_else(|| {
                    format!("tema '{name}' no existe; hay: {}", crate::ui::theme::THEMES.map(|t| t.0).join(", "))
                })?;
                (v["accent"], v["background"]) = (serde_json::json!(acc), serde_json::json!(bg));
                continue;
            }
            if v.get(k).is_none() {
                return Err(format!("ajuste desconocido '{k}'"));
            }
            v[k] = val.clone();
        }
        serde_json::from_value(v).map_err(|e| format!("ajuste inválido: {e}"))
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
    fn patch_merges_fields_and_rejects_bad_types() {
        let s = Settings::default();
        let n = s.patched(&serde_json::json!({ "ffmpeg_path": "C:/ff/ffmpeg.exe", "default_bpm": 90.0 })).unwrap();
        assert_eq!(n.ffmpeg_path, std::path::PathBuf::from("C:/ff/ffmpeg.exe"));
        assert_eq!(n.default_bpm, 90.0);
        assert_eq!(n.port, 47800);
        assert!(s.patched(&serde_json::json!({ "port": "no" })).is_err());
        assert!(s.patched(&serde_json::json!({ "puerto": 1 })).is_err());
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

    #[test]
    fn theme_by_name_sets_both_colours() {
        let s = Settings::default().patched(&serde_json::json!({ "theme": "neón" })).unwrap();
        let (_, acc, bg) = crate::ui::theme::THEMES[3];
        assert_eq!((s.accent, s.background), (acc, bg));
        assert!(Settings::default().patched(&serde_json::json!({ "theme": "nada" })).unwrap_err().contains("Medianoche"));
    }
}
