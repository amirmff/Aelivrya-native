# Aelivrya Native

A Rust + egui rebuild of [Aelivrya](https://github.com/amirmff/Aelivrya) — share one VPN connection
with every device on your Windows hotspot.

The Python/Tk build worked, but its UI was drawn through a 1990s canvas (no antialiasing, faked
rounded corners, fragile DPI) and every crash came from PyInstaller packaging. This is the same
product with a native renderer: GPU-drawn, antialiased at any DPI, one self-contained exe, instant
start.

> **Status: working port.** The shell, networking and sharing are all native now; devices,
> packaging and updates are next. See [Roadmap](#roadmap).

![Aelivrya Native](docs/screenshot.png)

## How it works

Two choices, then Start — the full reasoning is in [docs/DESIGN.md](docs/DESIGN.md).

| | |
|---|---|
| **Source** | a **VPN adapter** (its own connection profile is shared) or a **proxy** `host:port` |
| **Sink** | the **Wi-Fi adapter that broadcasts** the hotspot (`Auto` lets Windows choose) |

The app resolves the source to a real `ConnectionProfile` by interface GUID and **fails** if there
isn't one — it never silently shares a different connection. After starting it reports the adapter
that *actually* holds `192.168.137.1`, not the one you asked for.

## What works

| Area | State |
|---|---|
| Instrument shell — chrome, rail, dial, source/sink form, telemetry, log | working |
| Adapter enumeration (GUID identity, kind, state, IPv4) | native, `GetAdaptersAddresses` |
| Source resolution (adapter → connection profile) | native, WinRT, exact match or error |
| Hotspot control | native, `NetworkOperatorTetheringManager` |
| Hotspot adapter observation | native — reads the interface holding `192.168.137.1` |
| Hotspot client discovery | native, `GetIpNetTable` |
| Device access control | native `INetFwPolicy2` rules; limit, whitelist, ban |
| Proxy relay | HTTP/CONNECT relay + scoped firewall rule |
| Config + logs | `config.json` (GUIDs) + `logs\aelivrya_<ts>.log` |
| Updates | GitHub check, SHA-256 verification, self-replace |
| Diagnostics | `--diagnose` CLI and an in-app panel |
| Single exe | UAC manifest, DPI awareness, icon, version resource |

## Architecture

```
src/
├── main.rs            window creation, CLI (--diagnose/--start/--stop/--probe/…)
├── app.rs             state machine, actions, wiring
├── theme.rs           palette, typography, widget styling
├── ui.rs              chrome, rail, dial, source/sink form, telemetry, windows
└── core/
    ├── net.rs         adapters (GUID), clients, elevation
    ├── tethering.rs   profile/adapter resolution, configure, start, stop, observe
    ├── sharing.rs     orchestration + state machine
    ├── relay.rs       HTTP/CONNECT relay for proxy mode
    ├── access.rs      device policy → firewall rules
    ├── config.rs      persisted model (GUIDs, never names)
    ├── logging.rs     ring buffer + session file
    ├── update.rs      release check, SHA-256, self-replace
    ├── ics.rs         HNetCfg capability probe
    └── sha256.rs      digest (FIPS-tested)
```

Deliberate choices:

- **Identity is the interface GUID**, never the display name — names are localised and change.
- **No silent fallbacks.** A source that cannot be resolved is an error with a reason.
- **Observed, not assumed.** Every step is read back; telemetry shows what the OS reports.
- **Dependencies are pinned** (`eframe`/`egui` 0.29) so the build stays reproducible.
- **The UI never blocks.** Sharing runs on a worker thread.

## Measured

Aelivrya-native.exe --probe on a normal desktop:

| Call | Time |
|---|---|
| Adapter enumeration (GetAdaptersAddresses) | 3 ms |
| Hotspot state (WinRT) | 55 ms cold |
| Tethering client count | 15 ms |
| Hotspot neighbours (GetIpNetTable) | 0 ms |

The Python build spent seconds on PowerShell for the same information; that is the reason the
port exists.

## Install

Download **`Aelivrya.exe`** from [Releases](https://github.com/amirmff/Aelivrya-native/releases)
and run it. Accept the UAC prompt - ICS, the hotspot and firewall rules all need an elevated token.
One file, no installer, no runtime.

The binary embeds `requireAdministrator`, per-monitor-v2 DPI awareness, the icon and a version
resource; CI checks the first two on every tag and refuses to publish without them.

## Build

```powershell
rustup default stable-x86_64-pc-windows-msvc
$env:AELIVRYA_NO_MANIFEST = 1   # dev builds skip the UAC manifest
cargo test                # 9 unit tests
cargo run                 # debug
cargo build --release     # target\\release\\Aelivrya.exe (~3.2 MB)
```

Requires the MSVC C++ build tools (the linker) and Rust 1.75+.

## Roadmap

1. **Native sharing** — replace the PowerShell bridge with `NetworkOperatorTetheringManager` and
   the HNetCfg COM object directly.
2. **Devices and access** — done: policy is pure + unit-tested, enforcement uses INetFwPolicy2
   directly. Hard per-client blocking of *forwarded* traffic still needs a WFP filter.
3. **Packaging** — release profile, UAC manifest, embedded icon and version resource, signed-size
   single exe.
4. ~~**Updates**~~ — done: check, digest verification and self-replace, no PowerShell involved.
5. **Parity pass** — config migration from the Python build, ICS enable/disable.

## Licence

MIT for this port. The original project and its provenance are documented in
[Aelivrya](https://github.com/amirmff/Aelivrya/blob/main/NOTICE.md); it is based on
[Unteonm/VPNShare](https://github.com/Unteonm/VPNShare), which carries no licence.
