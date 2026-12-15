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

## What works

| Area | State |
|---|---|
| Instrument shell — custom chrome, rail, dial, telemetry, form, log | working |
| Adapter enumeration | native, via `GetAdaptersAddresses` |
| Hotspot client discovery | native, via `GetIpNetTable` |
| Elevation check | native, via the process token |
| Config load/save | working (`config.json` beside the exe) |
| Start / stop sharing | native, via WinRT NetworkOperatorTetheringManager |
| Hotspot state + client count | native, via the tethering manager |
| Devices window | live list, per-device **Ban/Allow**, device limit, whitelist mode, Apply, Clear blocks |
| Enforcement | native INetFwPolicy2 COM rules (Aelivrya Block <ip>), re-evaluated every 3 s |
| Single-exe packaging | 3.19 MB exe: UAC manifest, DPI awareness, icon, version resource |

## Architecture

```
src/
├── main.rs            window creation, viewport options
├── app.rs             state, frame loop, actions
├── theme.rs           palette, typography, widget styling
├── ui.rs              chrome, rail, dial, form, log, devices window
└── core/
    ├── net.rs         adapters, clients, elevation (IP Helper / token)
    ├── sharing.rs     ShareState + sharing orchestration
    ├── config.rs      serde settings
    └── logging.rs     in-memory ring the UI renders
```

Deliberate choices:

- **Dependencies are pinned** (`eframe`/`egui` 0.29). Newer egui releases changed the app trait and
  context API mid-port; pinning keeps the build reproducible.
- **The UI never blocks.** Sharing runs on a worker thread and reports through shared state.
- **Drawing over widgets.** The dial, rail, mark and hairlines are painted with egui primitives:
  the glow is a vertex-coloured triangle fan, the arch is a polyline. No textures, no bitmaps, so
  everything is sharp at any scale.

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
5. **Parity pass** — config migration from the Python build, log files on disk, proxy mode relay.

## Licence

MIT for this port. The original project and its provenance are documented in
[Aelivrya](https://github.com/amirmff/Aelivrya/blob/main/NOTICE.md); it is based on
[Unteonm/VPNShare](https://github.com/Unteonm/VPNShare), which carries no licence.
