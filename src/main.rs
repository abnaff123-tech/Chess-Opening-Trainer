#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod chess;
mod engine;
#[cfg(test)]
mod engine_tests;
mod net;
mod platform;
mod review;
mod store;
mod training;
mod ui;

/// Seconds since the Unix epoch.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 900.0])
            .with_min_inner_size([760.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native("Chess Opening Trainer", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
