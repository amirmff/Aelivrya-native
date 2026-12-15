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

    if std::env::args().any(|arg| arg == "--check-update") {
        check_update();
        return Ok(());
    }

    if std::env::args().any(|arg| arg == "--download-update") {
        download_update();
        return Ok(());
    }

    if std::env::args().any(|arg| arg == "--install-test") {
        install_test();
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

/// `--check-update`: ask GitHub for the latest release and print what was parsed.
fn check_update() {
    use std::time::Instant;

    let started = Instant::now();
    // Pretend to be an older build so a real release shows up in the output.
    match crate::core::update::check_result("0.0.0") {
        Ok(Some(release)) => {
            println!("release: {}", release.version);
            println!("tag:     {}", release.tag);
            println!("asset:   {}", release.asset_url);
            println!("size:    {} bytes", release.size);
            println!("digest:  {}", release.digest);
            println!("page:    {}", release.page);
            println!("notes:   {} chars", release.notes.len());
        }
        Ok(None) => println!("no newer release"),
        Err(message) => println!("update check failed: {message}"),
    }
    println!("elapsed: {} ms", started.elapsed().as_millis());
}

/// `--download-update`: fetch the release asset and verify its published digest.
fn download_update() {
    use std::time::Instant;

    let Some(release) = crate::core::update::check("0.0.0") else {
        println!("no release to download");
        return;
    };

    let started = Instant::now();
    match crate::core::update::download(&release.asset_url) {
        Ok(path) => {
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            println!("downloaded: {} ({} bytes)", path.display(), size);
            println!("expected:   {} bytes", release.size);
            match crate::core::update::verify(&path, &release.digest) {
                Ok(true) => println!("digest:     OK ({})", release.digest),
                Ok(false) => println!("digest:     MISMATCH"),
                Err(message) => println!("digest:     error {message}"),
            }
            println!("elapsed:    {} ms", started.elapsed().as_millis());
        }
        Err(message) => println!("download failed: {message}"),
    }
}

/// `--install-test`: exercise the swap helper against a sandbox file instead of this exe.
fn install_test() {
    let dir = std::env::temp_dir().join("aelivrya-install-test");
    let _ = std::fs::create_dir_all(&dir);
    let new_exe = dir.join("new.bin");
    let target = dir.join("target.bin");
    std::fs::write(&new_exe, b"NEW-BUILD").unwrap();
    std::fs::write(&target, b"OLD-BUILD").unwrap();

    println!("before: {}", String::from_utf8_lossy(&std::fs::read(&target).unwrap()));
    match crate::core::update::install(&new_exe, &target) {
        Ok(()) => println!("helper spawned; this process now exits so it can swap"),
        Err(message) => println!("install failed: {message}"),
    }
}