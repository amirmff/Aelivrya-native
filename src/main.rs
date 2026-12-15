//! Aelivrya — share one VPN connection with every device on the hotspot.
//!
//! Native Windows build: Rust + egui. No Python, no Tk, no PowerShell in the render path.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod theme;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aelivrya")
            .with_inner_size([1060.0, 780.0])
            .with_min_inner_size([960.0, 690.0])
            .with_decorations(false),
        ..Default::default()
    };

    eframe::run_native(
        "Aelivrya",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
