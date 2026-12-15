//! Settings persisted next to the executable.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub sharing_mode: String,
    pub source_adapter: String,
    pub vpn_adapter: String,
    pub hotspot_adapter: String,
    pub hotspot_ssid: String,
    pub hotspot_password: String,
    pub hotspot_band: String,
    pub auto_start_hotspot: bool,
    pub relay_port: u16,
    pub max_devices: u32,
    pub whitelist_only: bool,
    pub whitelist_macs: String,
    pub banned_macs: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sharing_mode: "vpn_adapter".into(),
            source_adapter: String::new(),
            vpn_adapter: String::new(),
            hotspot_adapter: String::new(),
            hotspot_ssid: "Aelivrya".into(),
            hotspot_password: "ChangeMe123!".into(),
            hotspot_band: "2.4".into(),
            auto_start_hotspot: true,
            relay_port: 8888,
            max_devices: 0,
            whitelist_only: false,
            whitelist_macs: String::new(),
            banned_macs: String::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        crate::core::app_dir().join("config.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(Self::path(), text)
    }
}
