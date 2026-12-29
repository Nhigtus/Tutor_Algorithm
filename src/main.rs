#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod c;
mod doc;
mod examples;
mod history;
mod lab;
mod lang;
mod narrate;
mod runner;
mod theme;
mod update;
mod views;
mod viz;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// La app pide volver a abrirse, ya actualizada.
pub static RESTART: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub struct Args {
    pub file: Option<PathBuf>,
    pub run: bool,
    pub step: Option<usize>,
    pub theme: Option<String>,
    pub mode: Option<app::Mode>,
    pub compare: Option<(String, String)>,
    pub memory: bool,
    pub capture: Option<PathBuf>,
}

impl Args {
    /// tutor_algorithm [archivo] [--ejecutar] [--paso N] [--tema NOMBRE]
    ///     [--vista construir|ver|medir|comparar] [--comparar A B] [--memoria] [--captura imagen.png]
    fn read() -> Args {
        let mut a = Args::default();
        let mut it = std::env::args().skip(1);
        while let Some(x) = it.next() {
            match x.as_str() {
                "--ejecutar" => a.run = true,
                "--paso" => a.step = it.next().and_then(|n| n.parse().ok()).map(|n: usize| n.saturating_sub(1)),
                "--vista" => {
                    let name = it.next().unwrap_or_default().to_lowercase();
                    a.mode = app::Mode::ALL.into_iter().find(|m| m.name().to_lowercase() == name);
                }
                "--comparar" => {
                    a.compare = it.next().zip(it.next());
                    a.mode = Some(app::Mode::Compare);
                }
                "--memoria" => a.memory = true,
                "--captura" => a.capture = it.next().map(PathBuf::from),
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
            .with_app_id(ID)
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([720.0, 420.0]),
        ..Default::default()
    };
    keep_old_data();
    // Se averigua antes: en Linux la ruta cambia cuando se reemplaza el archivo.
    let exe = std::env::current_exe();
    eframe::run_native(ID, options, Box::new(|cc| Ok(Box::new(app::App::new(cc, args)))))?;
    if RESTART.load(Ordering::Relaxed) {
        if let Ok(exe) = exe {
            let _ = std::process::Command::new(exe).spawn();
        }
    }
    Ok(())
}

const ID: &str = "tutor_algorithm";

/// La versión 0.1 se llamaba «trazo»: conserva su sesión y sus temas.
fn keep_old_data() {
    let sessions = eframe::storage_dir("trazo").zip(eframe::storage_dir(ID));
    let config = theme::config_dir().map(|d| (d.with_file_name("trazo"), d));
    for (old, new) in sessions.into_iter().chain(config) {
        if old.is_dir() && !new.exists() {
            let _ = std::fs::rename(old, new);
        }
    }
}
