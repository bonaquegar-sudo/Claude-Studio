//! Per-user install with no script and no admin rights: copies estudio.exe to
//! %LOCALAPPDATA%\Programs\Estudio and adds that folder to the user's PATH.
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Programs").join("Estudio")
}

/// True when this exe is not the installed copy and none is installed yet: worth offering to install.
pub fn should_offer() -> bool {
    cfg!(windows) && !cfg!(debug_assertions) && !dir().join("estudio.exe").exists() && std::env::current_exe().is_ok_and(|e| !e.starts_with(dir()))
}

/// Copies `exe` into `dest` (replacing an older copy).
fn copy_to(exe: &Path, dest: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("no pude crear {}: {e}", dest.display()))?;
    let target = dest.join("estudio.exe");
    if exe != target {
        std::fs::copy(exe, &target).map_err(|e| format!("no pude copiar a {}: {e}", target.display()))?;
    }
    Ok(target)
}

/// `path` with `dir` added, unless it is already there.
fn with_dir(path: &str, dir: &str) -> Option<String> {
    if path.split(';').any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\'))) {
        return None;
    }
    Some(if path.is_empty() { dir.to_string() } else { format!("{};{dir}", path.trim_end_matches(';')) })
}

#[cfg(windows)]
fn add_to_path(dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("reg").args(["query", r"HKCU\Environment", "/v", "Path"]).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    // Line: "    Path    REG_EXPAND_SZ    C:\a;C:\b" (missing value = empty PATH).
    let text = String::from_utf8_lossy(&out.stdout);
    let (kind, current) = text
        .lines()
        .find_map(|l| {
            let mut it = l.trim().splitn(3, "    ");
            (it.next()? == "Path").then(|| (it.next().unwrap_or("REG_EXPAND_SZ").trim().to_string(), it.next().unwrap_or("").trim().to_string()))
        })
        .unwrap_or(("REG_EXPAND_SZ".into(), String::new()));
    let Some(new) = with_dir(&current, &dir.to_string_lossy()) else { return Ok(()) };
    let ok = Command::new("reg").args(["add", r"HKCU\Environment", "/v", "Path", "/t", &kind, "/d", &new, "/f"]).creation_flags(NO_WINDOW).status().map_err(|e| e.to_string())?;
    if !ok.success() {
        return Err("no pude añadir Estudio al PATH".into());
    }
    // Tell Explorer, so new terminals see the new PATH without logging out.
    unsafe extern "system" {
        fn SendMessageTimeoutW(h: isize, msg: u32, w: usize, l: *const u16, flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    let env: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut r = 0;
    unsafe { SendMessageTimeoutW(0xffff, 0x001A, 0, env.as_ptr(), 0x0002, 2000, &mut r) }; // HWND_BROADCAST, WM_SETTINGCHANGE, SMTO_ABORTIFHUNG
    Ok(())
}

#[cfg(not(windows))]
fn add_to_path(_: &Path) -> Result<(), String> {
    Ok(())
}

/// Installs the running exe. Returns where it went.
pub fn install() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let target = copy_to(&exe, &dir())?;
    add_to_path(&dir())?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_gets_the_dir_once() {
        assert_eq!(with_dir(r"C:\a;C:\b", r"C:\E").as_deref(), Some(r"C:\a;C:\b;C:\E"));
        assert_eq!(with_dir(r"C:\a;", r"C:\E").as_deref(), Some(r"C:\a;C:\E"));
        assert_eq!(with_dir("", r"C:\E").as_deref(), Some(r"C:\E"));
        assert_eq!(with_dir(r"C:\a;c:\e\", r"C:\E"), None);
    }

    #[test]
    fn copy_replaces_an_older_copy() {
        let d = std::env::temp_dir().join("estudio-install-test");
        let _ = std::fs::remove_dir_all(&d);
        let src = std::env::temp_dir().join("estudio-install-src.exe");
        std::fs::write(&src, b"v1").unwrap();
        copy_to(&src, &d).unwrap();
        std::fs::write(&src, b"v2").unwrap();
        let t = copy_to(&src, &d).unwrap();
        assert_eq!(std::fs::read(t).unwrap(), b"v2");
    }
}
