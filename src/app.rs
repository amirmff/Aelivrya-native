//! Application state and the frame loop. UI drawing lives in `ui.rs`.

use std::time::{Duration, Instant};

use crate::core::access::{self, Policy};
use crate::core::config::Config;
use crate::core::logging::Log;
use crate::core::net::{self, Adapter, Client};
use crate::core::sharing::{ShareState, Sharing};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Vpn,
    Proxy,
}

impl Mode {
    pub fn from_config(value: &str) -> Self {
        if value == "system_proxy" {
            Self::Proxy
        } else {
            Self::Vpn
        }
    }

    pub fn to_config(self) -> &'static str {
        match self {
            Self::Vpn => "vpn_adapter",
            Self::Proxy => "system_proxy",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Vpn => "VPN",
            Self::Proxy => "PROXY",
        }
    }
}

pub struct App {
    pub cfg: Config,
    pub mode: Mode,
    pub adapters: Vec<Adapter>,
    pub clients: Vec<Client>,
    pub log: Log,
    pub sharing: Sharing,
    pub devices_open: bool,
    pub log_open: bool,
    pub elevated: bool,
    pub alert: Option<String>,
    pub limit_text: String,
    pub blocked_ips: Vec<String>,
    enforce_note: bool,
    last_adapters: Instant,
    last_clients: Instant,
    last_enforce: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::theme::install_fonts(&cc.egui_ctx);
        crate::theme::install_style(&cc.egui_ctx);

        let cfg = Config::load();
        let mode = Mode::from_config(&cfg.sharing_mode);
        let log = Log::to_disk(800, &crate::core::app_dir());
        log.info(format!("Aelivrya {} (native)", env!("CARGO_PKG_VERSION")));
        if let Some(path) = log.path() {
            log.debug(format!("Log file: {}", path.display()));
        }

        let elevated = net::is_elevated();
        if elevated {
            log.info("Running elevated.");
        } else {
            log.warn("Not elevated - ICS and the hotspot will fail.");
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
            mode,
            limit_text: cfg.max_devices.to_string(),
            cfg,
            adapters,
            clients: Vec::new(),
            log,
            sharing: Sharing::new(Log::new(800)),
            devices_open: false,
            log_open: false,
            elevated,
            alert: None,
            blocked_ips: Vec::new(),
            enforce_note: false,
            last_adapters: Instant::now(),
            last_clients: Instant::now(),
            last_enforce: Instant::now(),
        };
        app.sharing = Sharing::new(app.log.clone());
        app.autoselect();
        app.sharing.refresh_state_from_system();
        if app.sharing.is_running() {
            app.log.info("A hotspot is already running; adopting it.");
        }
        app
    }

    /// Pick sensible adapters on first run: the physical uplink and the tunnel.
    fn autoselect(&mut self) {
        if self.cfg.vpn_adapter.is_empty()
            || !self.adapters.iter().any(|a| a.name == self.cfg.vpn_adapter)
        {
            self.cfg.vpn_adapter = self
                .adapters
                .iter()
                .find(|a| a.kind == net::AdapterKind::Vpn && a.up)
                .or_else(|| self.adapters.iter().find(|a| a.up))
                .map(|a| a.name.clone())
                .unwrap_or_default();
        }
        if self.cfg.source_adapter.is_empty()
            || !self.adapters.iter().any(|a| a.name == self.cfg.source_adapter)
        {
            self.cfg.source_adapter = self
                .adapters
                .iter()
                .find(|a| matches!(a.kind, net::AdapterKind::Wlan | net::AdapterKind::Ethernet) && a.up)
                .map(|a| a.name.clone())
                .unwrap_or_default();
        }
    }

    pub fn policy(&self) -> Policy {
        Policy {
            max_devices: self.limit_text.trim().parse().unwrap_or(0),
            whitelist_only: self.cfg.whitelist_only,
            whitelist: access::parse_list(&self.cfg.whitelist_macs),
            banned: access::parse_list(&self.cfg.banned_macs),
        }
    }

    /// Re-evaluate who may stay and push the result into the firewall.
    pub fn enforce(&mut self) {
        if !self.elevated {
            if !self.enforce_note {
                self.enforce_note = true;
                self.log.warn("Device controls need administrator rights.");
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

    pub fn allow(&mut self, mac: &str) {
        let mac = access::normalise_mac(mac);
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

    pub fn state(&self) -> ShareState {
        self.sharing.state()
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        // Adapters change rarely; clients only matter while sharing.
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
            if let Some(adapter) = self.adapters.iter().find(|a| a.ipv4.as_deref() == Some("192.168.137.1")) {
                let _ = adapter;
            }
        } else if !self.sharing.is_running() {
            self.clients.clear();
        }

        if self.sharing.is_running() && self.last_enforce.elapsed() > Duration::from_secs(3) {
            self.last_enforce = Instant::now();
            self.enforce();
        }

        if !self.sharing.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(500));
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub fn start(&mut self) {
        if self.cfg.vpn_adapter.is_empty() {
            self.alert = Some("Select the VPN adapter to share first.".into());
            return;
        }
        self.alert = None;
        self.cfg.sharing_mode = self.mode.to_config().into();
        let _ = self.cfg.save();
        self.sharing.start(&self.cfg);
    }

    pub fn stop(&mut self) {
        self.alert = None;
        self.sharing.stop();
    }

    pub fn save(&mut self) {
        self.cfg.max_devices = self.limit_text.trim().parse().unwrap_or(0);
        match self.cfg.save() {
            Ok(()) => self.log.info("Settings saved."),
            Err(exc) => self.log.error(format!("Could not save settings: {exc}")),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        crate::ui::draw(self, ctx);
    }
}
