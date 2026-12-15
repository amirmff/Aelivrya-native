//! Sharing orchestration: hotspot + ICS.
//!
//! The Windows entry points are WinRT (`NetworkOperatorTetheringManager`) and the HNetCfg COM
//! object. WinRT's async operations and COM automation are the two things that cost the Python
//! build its minute-long starts, so they are called once, in a worker thread, and the UI never
//! blocks. For this first milestone the calls go through a short PowerShell bridge; the trait
//! boundary below is where the native winrt/COM implementation drops in without touching the UI.

use std::process::Command;
use std::sync::{Arc, Mutex};

use super::config::Config;
use super::logging::Log;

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
}

const AWAIT_HELPER: &str = r#"
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,ContentType=WindowsRuntime]
$null = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager,Windows.Networking.NetworkOperators,ContentType=WindowsRuntime]
function Await($WinRtTask, $ResultType) {
    $asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and
        $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
    })[0]
    $netTask = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
"#;

impl Sharing {
    pub fn new(log: Log) -> Self {
        Self {
            state: Arc::new(Mutex::new(ShareState::Stopped)),
            busy: Arc::new(Mutex::new(false)),
            log,
        }
    }

    pub fn state(&self) -> ShareState {
        self.state.lock().map(|s| s.clone()).unwrap_or(ShareState::Stopped)
    }

    pub fn is_busy(&self) -> bool {
        self.busy.lock().map(|b| *b).unwrap_or(false)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state(), ShareState::Running { .. })
    }

    fn set(&self, state: ShareState) {
        self.log
            .debug(format!("[state] {}", state.word().to_lowercase()));
        if let Ok(mut slot) = self.state.lock() {
            *slot = state;
        }
    }

    /// Start the hotspot from the selected VPN adapter's connection profile.
    pub fn start(&self, cfg: &Config) {
        if self.is_busy() {
            return;
        }
        let log = self.log.clone();
        let state = Arc::clone(&self.state);
        let busy = Arc::clone(&self.busy);
        let ssid = cfg.hotspot_ssid.clone();
        let passphrase = cfg.hotspot_password.clone();
        let adapter = cfg.vpn_adapter.clone();

        let script = format!(
            r#"
$ErrorActionPreference = 'Stop'
{AWAIT}
sc.exe config SharedAccess start= auto | Out-Null
Restart-Service SharedAccess -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1
$profiles = @([Windows.Networking.Connectivity.NetworkInformation]::GetConnectionProfiles())
$profile = $profiles | Where-Object {{ $_.ProfileName -eq '{adapter}' }} | Select-Object -First 1
if (-not $profile) {{ $profile = [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile() }}
if (-not $profile) {{ throw 'No connection profile for the selected adapter' }}
$mgr = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager]::CreateFromConnectionProfile($profile)
$want = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringAccessPointConfiguration]::new()
$want.Ssid = '{ssid}'
$want.Passphrase = '{passphrase}'
try {{
    $r = Await ($mgr.ConfigureAccessPointAsync($want)) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult])
}} catch {{ }}
if ($mgr.TetheringOperationalState -ne [Windows.Networking.NetworkOperators.TetheringOperationalState]::On) {{
    $r = Await ($mgr.StartTetheringAsync()) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult])
    if ($r.Status -ne [Windows.Networking.NetworkOperators.TetheringOperationStatus]::Success) {{ throw "StartTethering failed: $($r.Status)" }}
}}
Start-Sleep -Seconds 2
$ap = $mgr.GetCurrentAccessPointConfiguration()
Write-Output "SSID:$($ap.Ssid)"
"#,
            AWAIT = AWAIT_HELPER,
            adapter = adapter.replace('\'', "''"),
            ssid = ssid.replace('\'', "''"),
            passphrase = passphrase.replace('\'', "''"),
        );

        if let Ok(mut b) = busy.lock() {
            *b = true;
        }
        self.set(ShareState::Starting);

        std::thread::spawn(move || {
            log.info("Starting hotspot from the VPN profile\u{2026}");
            let output = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &script,
                ])
                .output();

            let next = match output {
                Ok(out) if out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    for line in text.lines().filter(|l| !l.trim().is_empty()) {
                        log.info(line.trim().to_string());
                    }
                    log.info("Hotspot is up.");
                    ShareState::Running { clients: 0 }
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr);
                    let message = err.lines().last().unwrap_or("start failed").trim().to_string();
                    log.error(format!("Could not start sharing: {message}"));
                    ShareState::Error(message)
                }
                Err(exc) => {
                    log.error(format!("Could not run the sharing bridge: {exc}"));
                    ShareState::Error(exc.to_string())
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

        let script = format!(
            r#"
$ErrorActionPreference = 'SilentlyContinue'
{AWAIT}
$profiles = @([Windows.Networking.Connectivity.NetworkInformation]::GetConnectionProfiles())
$internet = [Windows.Networking.Connectivity.NetworkInformation]::GetInternetConnectionProfile()
if ($internet) {{ $profiles += $internet }}
$off = $false
foreach ($p in $profiles) {{
    if ($null -eq $p) {{ continue }}
    $m = [Windows.Networking.NetworkOperators.NetworkOperatorTetheringManager]::CreateFromConnectionProfile($p)
    if ($m.TetheringOperationalState -eq [Windows.Networking.NetworkOperators.TetheringOperationalState]::On) {{
        Await ($m.StopTetheringAsync()) ([Windows.Networking.NetworkOperators.NetworkOperatorTetheringOperationResult]) | Out-Null
        $off = $true
    }}
}}
if ($off) {{ Write-Output 'stopped' }} else {{ Write-Output 'already-off' }}
"#,
            AWAIT = AWAIT_HELPER,
        );

        if let Ok(mut b) = busy.lock() {
            *b = true;
        }
        self.set(ShareState::Stopping);

        std::thread::spawn(move || {
            let output = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &script,
                ])
                .output();

            match output {
                Ok(out) if out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    log.info(format!("Hotspot off ({})", text.trim()));
                    if let Ok(mut slot) = state.lock() {
                        *slot = ShareState::Stopped;
                    }
                }
                _ => {
                    log.warn("Stop reported an error; hotspot may still be on.");
                    if let Ok(mut slot) = state.lock() {
                        *slot = ShareState::Stopped;
                    }
                }
            }
            if let Ok(mut b) = busy.lock() {
                *b = false;
            }
        });
    }
}
