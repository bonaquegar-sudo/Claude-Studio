#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod command;
mod dsp;
mod export;
mod mcp;
mod project;
mod render;
mod server;
mod settings;
mod ui;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if let Err(e) = mcp::run() {
            eprintln!("estudio mcp: {e}");
        }
        return;
    }
    if let Err(e) = ui::run() {
        eprintln!("estudio: {e}");
    }
}
