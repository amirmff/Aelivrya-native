//! WinRT Mobile Hotspot control, called directly instead of through a shell.
//!
//! `NetworkOperatorTetheringManager` is the same API the Python build reached through
//! PowerShell, so removing the bridge removes the multi-second startup cost with it.

use windows::core::{init_mta, HSTRING};
use windows::Networking::Connectivity::{ConnectionProfile, NetworkInformation};
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringAccessPointConfiguration, NetworkOperatorTetheringManager,
    TetheringOperationalState, TetheringOperationStatus, TetheringWiFiBand,
};
use windows::Foundation::Collections::IVectorView;

fn profiles() -> Vec<ConnectionProfile> {
    let mut out = Vec::new();
    if let Ok(list) = NetworkInformation::GetConnectionProfiles() {
        let list: IVectorView<ConnectionProfile> = list;
        if let Ok(size) = list.Size() {
            for index in 0..size {
                if let Ok(profile) = list.GetAt(index) {
                    out.push(profile);
                }
            }
        }
    }
    if let Ok(internet) = NetworkInformation::GetInternetConnectionProfile() {
        out.push(internet);
    }
    out
}

/// Manager for a named profile when one matches, else whichever profile has internet.
pub fn manager(preferred: &str) -> Result<NetworkOperatorTetheringManager, String> {
    init_mta().map_err(|e| format!("WinRT init failed: {e}"))?;

    let all = profiles();
    let chosen = all
        .iter()
        .find(|p| {
            p.ProfileName()
                .map(|name| name.to_string_lossy() == preferred)
                .unwrap_or(false)
        })
        .or_else(|| all.last())
        .cloned()
        .ok_or_else(|| "No connection profile available".to_string())?;

    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&chosen)
        .map_err(|e| format!("Could not open the tethering manager: {e}"))
}

pub fn is_on(preferred: &str) -> bool {
    match manager(preferred) {
        Ok(m) => matches!(
            m.TetheringOperationalState(),
            Ok(TetheringOperationalState::On)
        ),
        Err(_) => false,
    }
}

pub fn client_count(preferred: &str) -> u32 {
    manager(preferred)
        .and_then(|m| m.ClientCount().map_err(|e| e.to_string()))
        .unwrap_or(0)
}

pub fn current_ssid(preferred: &str) -> Option<String> {
    let manager = manager(preferred).ok()?;
    let config = manager.GetCurrentAccessPointConfiguration().ok()?;
    config.Ssid().ok().map(|s| s.to_string_lossy())
}

/// Configure the access point, then start it. Windows still applies the configuration when
/// the operation reports a failure, so the SSID is read back instead of trusted.
pub fn start(preferred: &str, ssid: &str, passphrase: &str) -> Result<String, String> {
    let manager = manager(preferred)?;

    let config = NetworkOperatorTetheringAccessPointConfiguration::new()
        .map_err(|e| format!("Could not build the hotspot configuration: {e}"))?;
    let _ = config.SetSsid(&HSTRING::from(ssid));
    let _ = config.SetPassphrase(&HSTRING::from(passphrase));
    let _ = config.SetBand(TetheringWiFiBand::TwoPointFourGigahertz);

    if let Ok(action) = manager.ConfigureAccessPointAsync(&config) {
        let _ = action.join();
    }

    if !matches!(
        manager.TetheringOperationalState(),
        Ok(TetheringOperationalState::On)
    ) {
        let op = manager
            .StartTetheringAsync()
            .map_err(|e| format!("StartTethering call failed: {e}"))?;
        let result = op
            .join()
            .map_err(|e| format!("StartTethering failed: {e}"))?;
        let status = result
            .Status()
            .map_err(|e| format!("StartTethering returned no status: {e}"))?;
        if status != TetheringOperationStatus::Success {
            return Err(format!("Windows refused to start the hotspot: {status:?}"));
        }
    }

    let actual = current_ssid(preferred).unwrap_or_else(|| ssid.to_string());
    Ok(actual)
}

pub fn stop(preferred: &str) -> Result<(), String> {
    let manager = manager(preferred)?;
    if !matches!(
        manager.TetheringOperationalState(),
        Ok(TetheringOperationalState::On)
    ) {
        return Ok(());
    }
    let op = manager
        .StopTetheringAsync()
        .map_err(|e| format!("StopTethering call failed: {e}"))?;
    let result = op.join().map_err(|e| format!("StopTethering failed: {e}"))?;
    let status = result.Status().map_err(|e| e.to_string())?;
    if status != TetheringOperationStatus::Success {
        return Err(format!("Windows refused to stop the hotspot: {status:?}"));
    }
    Ok(())
}
