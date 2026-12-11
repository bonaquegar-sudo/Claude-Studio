//! A project is a folder: one song, its samples, tools and plugins, isolated per Claude Code session.
use crate::project::Project;
use serde_json::json;
use std::path::{Path, PathBuf};

pub const PROJECT_FILE: &str = "proyecto.estudio";
const CLAUDE_MD: &str = include_str!("../plantilla/CLAUDE.md");
const SKILL_MD: &str = include_str!("../.claude/skills/estudio-beats/SKILL.md");
const DRILL_MD: &str = include_str!("../.claude/skills/estudio-beats/referencia-drill-uk.md");
const VSCO_PY: &str = include_str!("../.claude/skills/estudio-beats/vsco.py");

fn write_new(path: &Path, content: &str) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, content).map_err(|e| format!("no se pudo crear {}: {e}", path.display()))
}

/// Creates (or completes) a project folder. Never overwrites existing files.
pub fn create(dir: &Path, exe: &Path) -> Result<(), String> {
    for sub in ["samples", "herramientas", "plugins", "exports"] {
        std::fs::create_dir_all(dir.join(sub)).map_err(|e| format!("no se pudo crear {}: {e}", dir.join(sub).display()))?;
    }
    write_new(&dir.join(PROJECT_FILE), &serde_json::to_string_pretty(&Project::new_default()).unwrap())?;
    let mcp = json!({ "mcpServers": { "estudio": { "command": exe.to_string_lossy(), "args": ["mcp"] } } });
    write_new(&dir.join(".mcp.json"), &serde_json::to_string_pretty(&mcp).unwrap())?;
    write_new(&dir.join("CLAUDE.md"), CLAUDE_MD)?;
    write_new(&dir.join(".claude/skills/estudio-beats/SKILL.md"), SKILL_MD)?;
    write_new(&dir.join(".claude/skills/estudio-beats/referencia-drill-uk.md"), DRILL_MD)?;
    write_new(&dir.join(".claude/skills/estudio-beats/vsco.py"), VSCO_PY)?;
    write_new(&dir.join("herramientas/LEEME.md"), "# Herramientas de esta canción\n\n")
}

/// Where to keep the open project before replacing it: its own file, or the autosave if untitled.
pub fn stash_path(file: Option<&Path>) -> PathBuf {
    file.map(Path::to_path_buf).unwrap_or_else(|| crate::settings::config_dir().join("autosave.estudio"))
}

/// `<project folder>/samples` for a project file.
pub fn samples_dir(project_file: &Path) -> PathBuf {
    project_file.parent().unwrap_or(Path::new(".")).join("samples")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("estudio-folder-tests").join(name);
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn creates_isolated_project_folder() {
        let d = tmp("cancion");
        create(&d, Path::new("C:/apps/estudio.exe")).unwrap();
        for sub in ["samples", "herramientas", "plugins", "exports"] {
            assert!(d.join(sub).is_dir(), "{sub}");
        }
        let p: crate::project::Project = serde_json::from_str(&std::fs::read_to_string(d.join(PROJECT_FILE)).unwrap()).unwrap();
        assert!(!p.channels.is_empty());
        let mcp: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(d.join(".mcp.json")).unwrap()).unwrap();
        assert_eq!(mcp["mcpServers"]["estudio"]["command"], "C:/apps/estudio.exe");
        assert_eq!(mcp["mcpServers"]["estudio"]["args"][0], "mcp");
        assert!(std::fs::read_to_string(d.join("CLAUDE.md")).unwrap().contains("herramientas/"));
        assert!(d.join(".claude/skills/estudio-beats/SKILL.md").is_file());
        assert!(d.join(".claude/skills/estudio-beats/referencia-drill-uk.md").is_file());
        assert!(d.join(".claude/skills/estudio-beats/vsco.py").is_file());
    }

    #[test]
    fn create_never_overwrites_existing_files() {
        let d = tmp("existente");
        create(&d, Path::new("estudio")).unwrap();
        std::fs::write(d.join("CLAUDE.md"), "mío").unwrap();
        std::fs::write(d.join(PROJECT_FILE), "{}").unwrap();
        create(&d, Path::new("estudio")).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("CLAUDE.md")).unwrap(), "mío");
        assert_eq!(std::fs::read_to_string(d.join(PROJECT_FILE)).unwrap(), "{}");
    }

    #[test]
    fn stash_goes_to_file_or_autosave() {
        assert_eq!(stash_path(Some(Path::new("C:/c/proyecto.estudio"))), PathBuf::from("C:/c/proyecto.estudio"));
        assert_eq!(stash_path(None), crate::settings::config_dir().join("autosave.estudio"));
    }

    #[test]
    fn project_dir_of_file() {
        assert_eq!(samples_dir(Path::new("C:/x/cancion/proyecto.estudio")), PathBuf::from("C:/x/cancion/samples"));
    }
}
