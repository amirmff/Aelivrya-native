//! Application state, actions and the frame loop. Drawing lives in `ui.rs`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::access::{self, Policy};
use crate::core::config::{Config, SourceMode};
use crate::core::logging::Log;
use crate::core::net::{self, Adapter, Client};
use crate::core::relay::Relay;
use crate::core::traffic::Meter;
use crate::core::sharing::{ShareState, Sharing};
use crate::core::update::{self, Release};

#[derive(Default)]
pub struct UpdateProgress {
    pub text: String,
    pub finished: bool,
    pub failed: bool,
}

pub struct App {
    pub cfg: Config,
    pub adapters: Vec<Adapter>,
    pub clients: Vec<Client>,
    pub log: Log,
    pub sharing: Sharing,
    pub devices_open: bool,
    pub log_open: bool,
    pub diagnostics_open: bool,
    pub elevated: bool,
    pub alert: Option<String>,
    pub limit_text: String,
    pub blocked_ips: Vec<String>,
    pub kicked: Vec<String>,
    pub meter: Meter,
    pub traffic_open: bool,
    pub relay: Option<Relay>,
    pub update: Option<Release>,
    pub update_status: Option<String>,
    pub update_dialog: bool,
    pub update_busy: bool,
    enforce_note: bool,
    should_exit: bool,
    incoming_update: Arc<Mutex<Option<Release>>>,
    progress: Arc<Mutex<UpdateProgress>>,
    last_adapters: Instant,
    last_clients: Instant,
    last_enforce: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::theme::install_fonts(&cc.egui_ctx);
        crate::theme::install_style(&cc.egui_ctx);

        let cfg = Config::load();
        let log = Log::to_disk(800, &crate::core::app_dir());
        log.info(format!("Aelivrya {} (native)", env!("CARGO_PKG_VERSION")));
        if let Some(path) = log.path() {
            log.debug(format!("Log file: {}", path.display()));
        }

        let elevated = net::is_elevated();
        if elevated {
            log.info("Running elevated.");
        } else {
            log.warn("Not elevated - firewall rules and ICS will be unavailable.");
        }

        let ics = crate::core::ics::capabilities();
        if ics.available {
            log.info(format!(
                "HNetCfg reachable; ICS installed: {}",
                ics.sharing_installed
            ));
        } else {
            log.warn(format!("HNetCfg unavailable: {}", ics.detail));
        }

        let adapters = net::adapters();
        log.info(format!("{} network adapters", adapters.len()));

        let mut app = Self {
            limit_text: cfg.max_devices.to_string(),
            cfg,
            adapters,
            clients: Vec::new(),
            log,
            sharing: Sharing::new(Log::new(400)),
            devices_open: false,
            log_open: false,
            diagnostics_open: false,
            elevated,
            alert: None,
            blocked_ips: Vec::new(),
            kicked: Vec::new(),
            meter: Meter::new(),
            traffic_open: false,
            relay: None,
            update: None,
            update_status: None,
            update_dialog: false,
            update_busy: false,
            enforce_note: false,
            should_exit: false,
            incoming_update: Arc::new(Mutex::new(None)),
            progress: Arc::new(Mutex::new(UpdateProgress::default())),
            last_adapters: Instant::now(),
            last_clients: Instant::now(),
            last_enforce: Instant::now(),
        };
        app.sharing = Sharing::new(app.log.clone());
        app.autoselect();
        app.start_update_check();
        app.sharing.refresh_state_from_system();
        app
    }

    /// Pick sensible adapters on first run: a tunnel as the source, a Wi-Fi radio as the sink.
    pub fn autoselect(&mut self) {
        let has = |list: &[Adapter], guid: &str| list.iter().any(|a| a.guid == guid);

        if self.cfg.source_adapter_guid.is_empty()
            || !has(&self.adapters, &self.cfg.source_adapter_guid)
        {
            self.cfg.source_adapter_guid = self
                .adapters
                .iter()
                .find(|a| a.kind == net::AdapterKind::Vpn && a.up)
                .or_else(|| self.adapters.iter().find(|a| a.up))
                .map(|a| a.guid.clone())
                .unwrap_or_default();
        }

        if !self.cfg.hotspot_adapter_guid.is_empty()
            && !has(&self.adapters, &self.cfg.hotspot_adapter_guid)
        {
            self.cfg.hotspot_adapter_guid.clear();
        }
    }

    pub fn source_mode(&self) -> SourceMode {
        self.cfg.source_mode()
    }

    pub fn source_adapter(&self) -> Option<&Adapter> {
        self.adapters
            .iter()
            .find(|a| a.guid == self.cfg.source_adapter_guid)
    }

    pub fn hotspot_adapter(&self) -> Option<&Adapter> {
        self.adapters
            .iter()
            .find(|a| a.guid == self.cfg.hotspot_adapter_guid)
    }

    /// Wi-Fi radios that can host an access point, plus the current choice if it is stale.
    pub fn wifi_adapters(&self) -> Vec<&Adapter> {
        self.adapters.iter().filter(|a| a.is_wifi()).collect()
    }

    pub fn state(&self) -> ShareState {
        self.sharing.state()
    }

    pub fn relay_port(&self) -> u16 {
        self.relay
            .as_ref()
            .map(|relay| relay.port())
            .unwrap_or(self.cfg.relay_port)
    }

    pub fn start(&mut self) {
        if self.state() != ShareState::Stopped && !matches!(self.state(), ShareState::Error(_)) {
            return;
        }
        self.alert = None;

        if self.source_mode() == SourceMode::Vpn {
            match self.source_adapter() {
                None => {
                    self.alert = Some("Select a VPN adapter as the source.".into());
                    return;
                }
                Some(adapter) if !adapter.up => {
                    self.alert = Some(format!("'{}' is down - start the VPN first.", adapter.name));
                    return;
                }
                Some(_) => {}
            }
        }
        if let Some(adapter) = self.hotspot_adapter() {
            if !adapter.is_wifi() {
                self.alert = Some(format!(
                    "'{}' is not a Wi-Fi adapter and cannot host the hotspot.",
                    adapter.name
                ));
                return;
            }
        }

        if self.source_mode() == SourceMode::Proxy {
            match Relay::start(self.cfg.relay_port) {
                Ok(relay) => {
                    let port = relay.port();
                    self.log.info(format!(
                        "Relay listening on 0.0.0.0:{port} (clients: 192.168.137.1:{port})"
                    ));
                    self.relay = Some(relay);
                    match access::allow_relay(port) {
                        Ok(()) => self.log.debug("Relay firewall rule applied."),
                        Err(message) => self
                            .log
                            .warn(format!("Could not open the relay port: {message}")),
                    }
                }
                Err(message) => {
                    self.alert = Some(message.clone());
                    self.log.error(message);
                    return;
                }
            }
        }

        let _ = self.cfg.save();
        self.sharing.start(&self.cfg);
    }

    pub fn stop(&mut self) {
        self.alert = None;
        if let Some(mut relay) = self.relay.take() {
            relay.stop();
            self.log.info("Relay stopped.");
        }
        self.sharing.stop();
    }

    pub fn save(&mut self) {
        self.cfg.max_devices = self.limit_text.trim().parse().unwrap_or(0);
        match self.cfg.save() {
            Ok(()) => self.log.info("Settings saved."),
            Err(exc) => self.log.error(format!("Could not save settings: {exc}")),
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.last_adapters.elapsed() > Duration::from_secs(4) {
            self.last_adapters = Instant::now();
            let before = self.adapters.len();
            self.adapters = net::adapters();
            if self.adapters.len() != before {
                self.log.info(format!("{} network adapters", self.adapters.len()));
            }
            self.autoselect();
        }

        if self.sharing.is_running() && self.last_clients.elapsed() > Duration::from_secs(2) {
            self.last_clients = Instant::now();
            self.clients = net::clients("192.168.137.");
            self.sharing.refresh_observed_adapter();
        } else if !self.sharing.is_running() {
            self.clients.clear();
        }

        // Traffic: totals/rates for the hotspot interface (Windows exposes no per-client counters).
        if self.sharing.is_running() {
            let guid = net::hotspot_adapter()
                .map(|adapter| adapter.guid)
                .unwrap_or_default();
            self.meter.sample(&guid);
            ctx.request_repaint_after(Duration::from_millis(500));
        } else if self.meter.traffic().sampled {
            self.meter.reset();
        }

        // Forget kicks for devices that have left, so the list cannot grow forever.
        if self.sharing.is_running() && !self.kicked.is_empty() {
            let present: Vec<String> = self
                .clients
                .iter()
                .map(|client| access::normalise_mac(&client.mac))
                .collect();
            self.kicked.retain(|mac| present.contains(mac));
        }

        if self.sharing.is_running() && self.last_enforce.elapsed() > Duration::from_secs(3) {
            self.last_enforce = Instant::now();
            self.enforce();
        }

        if let Ok(mut slot) = self.incoming_update.lock() {
            if let Some(release) = slot.take() {
                self.update = Some(release);
            }
        }

        if let Ok(guard) = self.progress.lock() {
            if !guard.text.is_empty() {
                self.update_status = Some(guard.text.clone());
            }
            if guard.finished {
                if guard.failed {
                    self.update_busy = false;
                } else {
                    self.should_exit = true;
                }
            }
        }

        if self.should_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Keep the dial animation smooth while a transition is in flight.
        match self.state() {
            ShareState::Starting | ShareState::Stopping => {
                ctx.request_repaint_after(Duration::from_millis(16))
            }
            _ if self.sharing.is_busy() => ctx.request_repaint_after(Duration::from_millis(100)),
            _ => ctx.request_repaint_after(Duration::from_millis(500)),
        }
    }

    // ---------------------------------------------------------------- updates

    fn start_update_check(&self) {
        let slot = Arc::clone(&self.incoming_update);
        let log = self.log.clone();
        std::thread::spawn(move || {
            match update::check_result(env!("CARGO_PKG_VERSION")) {
                Ok(Some(release)) => {
                    log.info(format!("Update available: {}", release.version));
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(release);
                    }
                }
                Ok(None) => log.debug("Up to date."),
                Err(message) => log.debug(format!("Update check: {message}")),
            }
        });
    }

    pub fn begin_update(&mut self) {
        let Some(release) = self.update.clone() else {
            return;
        };
        if self.update_busy {
            return;
        }
        self.update_busy = true;

        let progress = Arc::clone(&self.progress);
        let log = self.log.clone();
        std::thread::spawn(move || {
            let set = |text: &str, finished: bool, failed: bool| {
                if let Ok(mut guard) = progress.lock() {
                    guard.text = text.to_string();
                    guard.finished = finished;
                    guard.failed = failed;
                }
            };

            set("Downloading...", false, false);
            let path = match update::download(&release.asset_url) {
                Ok(path) => path,
                Err(message) => {
                    log.error(format!("Update download failed: {message}"));
                    set(&format!("Download failed: {message}"), true, true);
                    return;
                }
            };

            set("Verifying...", false, false);
            match update::verify(&path, &release.digest) {
                Ok(true) => {}
                Ok(false) => {
                    log.error("Update failed its digest check - not installed.");
                    set("Digest mismatch - not installed.", true, true);
                    return;
                }
                Err(message) => {
                    log.error(format!("Could not verify the update: {message}"));
                    set(&format!("Could not verify: {message}"), true, true);
                    return;
                }
            }

            let target = std::env::current_exe().unwrap_or_else(|_| path.clone());
            set("Restarting to install...", false, false);
            match update::install(&path, &target) {
                Ok(()) => {
                    log.info("Update staged; restarting.");
                    set("Restarting...", true, false);
                }
                Err(message) => {
                    log.error(format!("Could not stage the update: {message}"));
                    set(&format!("Install failed: {message}"), true, true);
                }
            }
        });
    }

    // ----------------------------------------------------------------- access

    pub fn policy(&self) -> Policy {
        Policy {
            max_devices: self.limit_text.trim().parse().unwrap_or(0),
            whitelist_only: self.cfg.whitelist_only,
            whitelist: access::parse_list(&self.cfg.whitelist_macs),
            banned: access::parse_list(&self.cfg.banned_macs),
            kicked: self.kicked.clone(),
        }
    }

    pub fn enforce(&mut self) {
        if !self.elevated {
            if !self.enforce_note {
                self.enforce_note = true;
                self.log
                    .warn("Device controls need administrator rights.");
            }
            return;
        }
        let blocked = access::decide(&self.policy(), &self.clients);
        let current: Vec<String> = blocked.iter().map(|b| b.ip.clone()).collect();
        if current == self.blocked_ips {
            return;
        }
        match access::apply(&blocked, &self.blocked_ips) {
            Ok(()) => {
                for entry in &blocked {
                    self.log.warn(format!(
                        "Blocked {} ({}) - {}",
                        entry.ip, entry.mac, entry.reason
                    ));
                }
                self.blocked_ips = current;
            }
            Err(message) => self
                .log
                .error(format!("Could not apply device rules: {message}")),
        }
    }

    pub fn ban(&mut self, mac: &str) {
        let mut list = access::parse_list(&self.cfg.banned_macs);
        let mac = access::normalise_mac(mac);
        if !list.contains(&mac) {
            list.push(mac);
        }
        self.cfg.banned_macs = list.join(",");
        let _ = self.cfg.save();
        self.enforce();
    }

    /// Kick: block until the device leaves. Not remembered across sessions.
    pub fn kick(&mut self, mac: &str) {
        let mac = access::normalise_mac(mac);
        if !self.kicked.contains(&mac) {
            self.kicked.push(mac.clone());
            self.log.warn(format!("Kicked {mac}"));
        }
        self.enforce();
    }

    pub fn allow(&mut self, mac: &str) {
        let mac = access::normalise_mac(mac);
        self.kicked.retain(|entry| entry != &mac);
        let list: Vec<String> = access::parse_list(&self.cfg.banned_macs)
            .into_iter()
            .filter(|entry| entry != &mac)
            .collect();
        self.cfg.banned_macs = list.join(",");
        let _ = self.cfg.save();
        self.enforce();
    }

    pub fn clear_blocks(&mut self) {
        match access::clear(&self.blocked_ips) {
            Ok(()) => {
                self.blocked_ips.clear();
                self.log.info("Cleared the Aelivrya firewall rules.");
            }
            Err(message) => self.log.error(format!("Could not clear rules: {message}")),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        crate::ui::draw(self, ctx);
    }
}
