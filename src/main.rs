//! Aelivrya — share one VPN connection with every device on the hotspot.
//!
//! Native Windows build: Rust + egui. No Python, no Tk, no PowerShell in the render path.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod theme;
mod ui;

fn main() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--probe") {
        probe();
        return Ok(());
    }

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

/// `--probe`: exercise the native calls and print timings without opening a window.
fn probe() {
    use std::time::Instant;

    println!("Aelivrya {} (probe)", env!("CARGO_PKG_VERSION"));

    let t = Instant::now();
    let elevated = crate::core::net::is_elevated();
    println!("elevated: {elevated}  ({} ms)", t.elapsed().as_millis());

    let t = Instant::now();
    let adapters = crate::core::net::adapters();
    println!("adapters: {}  ({} ms)", adapters.len(), t.elapsed().as_millis());
    for adapter in adapters.iter().take(8) {
        println!(
            "   {:<10} {:<22} {:<15} {}",
            adapter.kind.label(),
            adapter.name,
            adapter.ipv4.clone().unwrap_or_else(|| "-".into()),
            if adapter.up { "up" } else { "down" }
        );
    }

    let caps = crate::core::ics::capabilities();
    println!(
        "HNetCfg: available={} sharing_installed={} ({})",
        caps.available, caps.sharing_installed, caps.detail
    );

    let t = Instant::now();
    let on = crate::core::tethering::is_on("");
    println!("hotspot on: {on}  ({} ms)", t.elapsed().as_millis());

    if let Some(ssid) = crate::core::tethering::current_ssid("") {
        println!("hotspot ssid: {ssid}");
    }

    let t = Instant::now();
    let clients = crate::core::tethering::client_count("");
    println!("tethering clients: {clients}  ({} ms)", t.elapsed().as_millis());

    let t = Instant::now();
    let neighbours = crate::core::net::clients("192.168.137.");
    println!(
        "hotspot neighbours: {}  ({} ms)",
        neighbours.len(),
        t.elapsed().as_millis()
    );
    for client in neighbours.iter().take(8) {
        println!("   {}  {}", client.ip, client.mac);
    }
}