#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod doc;
mod examples;
mod runner;
mod theme;
mod views;
mod viz;

use std::path::PathBuf;

#[derive(Default)]
pub struct Args {
    pub file: Option<PathBuf>,
    pub run: bool,
    pub step: Option<usize>,
    pub theme: Option<String>,
}

impl Args {
    /// trazo [archivo.py] [--ejecutar] [--paso N] [--tema NOMBRE]
    fn read() -> Args {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(x) = it.next() {
            match x.as_str() {
                "--ejecutar" => a.run = true,
                "--paso" => a.step = it.next().and_then(|n| n.parse().ok()).map(|n: usize| n.saturating_sub(1)),
                "--tema" => a.theme = it.next(),
                _ => a.file = Some(x.into()),
            }
        }
        a.run |= a.step.is_some();
        a
    }
}

fn main() -> eframe::Result {
    let args = Args::read();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(app::NAME)
            .with_app_id("trazo")
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([720.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native("trazo", options, Box::new(|cc| Ok(Box::new(app::App::new(cc, args)))))
}
