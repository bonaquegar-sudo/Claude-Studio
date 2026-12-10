#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod analysis;
mod audio;
mod command;
mod dsp;
mod export;
mod folder;
mod install;
mod mcp;
mod plugins;
mod project;
mod render;
mod server;
mod settings;
mod stems;
mod ui;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if let Err(e) = mcp::run() {
            eprintln!("estudio mcp: {e}");
        }
        return;
    }
    let mut args = std::env::args().skip(1);
    let first = args.next();
    // Release builds have no console of their own: print to the terminal that launched us, if any.
    #[cfg(windows)]
    if matches!(first.as_deref(), Some("nuevo" | "instalar")) {
        unsafe extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        unsafe { AttachConsole(u32::MAX) }; // ATTACH_PARENT_PROCESS
    }
    let open = match first.as_deref() {
        Some("instalar") => {
            match install::install() {
                Ok(p) => println!("Estudio instalado en {}. Abre una terminal nueva y prueba:  estudio nuevo mi-beat", p.display()),
                Err(e) => eprintln!("estudio: {e}"),
            }
            return;
        }
        Some("nuevo") => {
            let Some(dir) = args.next().map(std::path::PathBuf::from) else {
                eprintln!("uso: estudio nuevo <carpeta>");
                return;
            };
            let exe = std::env::current_exe().unwrap_or_else(|_| "estudio".into());
            if let Err(e) = folder::create(&dir, &exe) {
                eprintln!("estudio: {e}");
                return;
            }
            println!("Proyecto listo en {}. Abre Claude Code en esa carpeta para trabajar en esta canción.", dir.display());
            Some(dir.join(folder::PROJECT_FILE))
        }
        Some(p) => {
            let p = std::path::PathBuf::from(p);
            // A folder opens its proyecto.estudio.
            Some(if p.is_dir() { p.join(folder::PROJECT_FILE) } else { p })
        }
        None => None,
    };
    if let Err(e) = ui::run(open) {
        eprintln!("estudio: {e}");
    }
}
