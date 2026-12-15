//! Sharing orchestration on top of the native WinRT tethering layer.
//!
//! Everything here runs off the UI thread: starting the hotspot blocks for a second or two
//! inside WinRT, and the frame loop must never wait on it.

use std::sync::{Arc, Mutex};

use super::config::Config;
use super::logging::Log;
use super::tethering;

#[derive(Clone, Debug, PartialEq)]
pub enum ShareState {
    Stopped,
    Starting,
    Running { clients: u32 },
    Stopping,
    Error(String),
}

impl ShareState {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Stopped => "Ready",
            Self::Starting => "Starting",
            Self::Running { .. } => "Sharing",
            Self::Stopping => "Stopping",
            Self::Error(_) => "Error",
        }
    }

    pub fn sub(&self) -> &'static str {
        match self {
            Self::Stopped => "idle",
            Self::Starting => "negotiating",
            Self::Running { .. } => "live",
            Self::Stopping => "tearing down",
            Self::Error(_) => "failed",
        }
    }
}

pub struct Sharing {
    state: Arc<Mutex<ShareState>>,
    busy: Arc<Mutex<bool>>,
    log: Log,
    profile: Arc<Mutex<String>>,
}

impl Sharing {
    pub fn new(log: Log) -> Self {
        Self {
            state: Arc::new(Mutex::new(ShareState::Stopped)),
            busy: Arc::new(Mutex::new(false)),
            log,
            profile: Arc::new(Mutex::new(String::new())),
        }
    }

    pub fn state(&self) -> ShareState {
        self.state
            .lock()
            .map(|s| s.clone())
            .unwrap_or(ShareState::Stopped)
    }

    pub fn is_busy(&self) -> bool {
        self.busy.lock().map(|b| *b).unwrap_or(false)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state(), ShareState::Running { .. })
    }

    pub fn client_count(&self) -> u32 {
        let profile = self.profile.lock().map(|p| p.clone()).unwrap_or_default();
        tethering::client_count(&profile)
    }

    fn set(&self, state: ShareState) {
        self.log
            .debug(format!("[state] {}", state.word().to_lowercase()));
        if let Ok(mut slot) = self.state.lock() {
            *slot = state;
        }
    }

    /// Adopt hotspots that were already running (app restarted, or started from Settings).
    pub fn refresh_state_from_system(&self) {
        let preferred = self.profile.lock().map(|p| p.clone()).unwrap_or_default();
        if tethering::is_on(&preferred) {
            let clients = tethering::client_count(&preferred);
            self.set(ShareState::Running { clients });
        }
    }

    pub fn start(&self, cfg: &Config) {
        if self.is_busy() {
            return;
        }

        if let Ok(mut slot) = self.profile.lock() {
            *slot = cfg.vpn_adapter.clone();
        }

        let log = self.log.clone();
        let state = Arc::clone(&self.state);
        let busy = Arc::clone(&self.busy);
        let preferred = cfg.vpn_adapter.clone();
        let ssid = cfg.hotspot_ssid.clone();
        let passphrase = cfg.hotspot_password.clone();

        if let Ok(mut b) = busy.lock() {
            *b = true;
        }
        self.set(ShareState::Starting);

        std::thread::spawn(move || {
            log.info("Starting the hotspot through WinRT\u{2026}");
            let next = match tethering::start(&preferred, &ssid, &passphrase) {
                Ok(actual_ssid) => {
                    log.info(format!("Hotspot is up: {actual_ssid}"));
                    ShareState::Running { clients: 0 }
                }
                Err(message) => {
                    log.error(format!("Could not start sharing: {message}"));
                    ShareState::Error(message)
                }
            };
            if let Ok(mut slot) = state.lock() {
                *slot = next;
            }
            if let Ok(mut b) = busy.lock() {
                *b = false;
            }
        });
    }

    pub fn stop(&self) {
        if self.is_busy() {
            return;
        }

        let log = self.log.clone();
        let state = Arc::clone(&self.state);
        let busy = Arc::clone(&self.busy);
        let preferred = self
            .profile
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default();

        if let Ok(mut b) = busy.lock() {
            *b = true;
        }
        self.set(ShareState::Stopping);

        std::thread::spawn(move || {
            match tethering::stop(&preferred) {
                Ok(()) => log.info("Hotspot stopped."),
                Err(message) => log.warn(format!("Stop reported: {message}")),
            }
            if let Ok(mut slot) = state.lock() {
                *slot = ShareState::Stopped;
            }
            if let Ok(mut b) = busy.lock() {
                *b = false;
            }
        });
    }
}
