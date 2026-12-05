mod audio;
mod command;
mod dsp;
mod export;
mod project;
mod render;
mod settings;
mod ui;

fn main() -> eframe::Result {
    ui::run()
}
