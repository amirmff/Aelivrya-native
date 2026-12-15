# Aelivrya Native — design

> Share **one** VPN connection with **every** device on a hotspot.

This document is the architecture the app is built from. Code follows it; when the code and this
document disagree, one of them is a bug.

---

## 1. The mental model

Two independent choices, then Start:

```
        SOURCE                                   SINK
  ┌──────────────────┐                  ┌───────────────────────┐
  │ VPN adapter      │                  │ Hotspot adapter       │
  │  or              │  ──────────────▶ │  (the radio that      │
  │ Proxy host:port  │                  │   broadcasts the AP)  │
  └──────────────────┘                  └───────────────────────┘
            │                                      │
            ▼                                      ▼
     where traffic leaves                  where clients attach
```

- **Source** answers *"whose internet do clients get?"*
- **Sink** answers *"which radio do they join?"*
- Everything else — SSID, password, band, device rules — hangs off the sink.

The old build conflated these: the VPN adapter was a name hint that fell back to the internet
profile, and the hotspot adapter was whatever Windows picked. That is the logic being replaced.

---

## 2. Data model

```rust
enum Source {
    Vpn   { adapter_guid: String },      // must resolve to a live ConnectionProfile
    Proxy { host: String, port: u16 },   // local HTTP/SOCKS? proxy on this PC
}

struct Hotspot {
    adapter_guid: Option<String>,        // None = let Windows choose, then report what it chose
    ssid: String,
    password: String,
    band: Band,                          // Any | TwoPointFour | Five
}

struct Config {
    source: Source,
    hotspot: Hotspot,
    relay_port: u16,                     // proxy mode only
    policy: DevicePolicy,                // limit, whitelist, bans
}
```

Adapter identity is the **interface GUID**, never the display name: names are localised, can
contain duplicates, and change when drivers reinstall. The UI shows names, the config stores GUIDs.

---

## 3. Resolution (the part that was wrong)

### 3.1 Source resolution

| Mode | Rule |
|---|---|
| **VPN** | Find the `ConnectionProfile` whose `NetworkAdapter().NetworkAdapterId()` equals the selected GUID. **If none exists, fail with `NoProfileForAdapter`** — never silently fall back to the internet profile. |
| **Proxy** | No profile needed. Clients are told to set an HTTP proxy; the relay forwards to `host:port`. The hotspot still needs *some* internet profile to share, so the physical uplink is used. |

### 3.2 Sink resolution

WinRT only exposes a `NetworkAdapter` through a `ConnectionProfile`, so:

1. If the user picked a hotspot adapter **and** a profile exists on it → use
   `CreateFromConnectionProfileWithTargetAdapter(profile, target)`.
2. If the user picked one but no profile exists → start with `CreateFromConnectionProfile` and
   **verify by observation**: after start, the AP interface is the adapter holding
   `192.168.137.1`. If that is not the requested adapter, the UI says so explicitly instead of
   pretending the choice took effect.
3. Auto → same as (2) without a request to check against.

This is a documented limitation of the platform, reported honestly rather than hidden.

---

## 4. Start / stop sequences

### Start

```
1. Guard: already busy? return.
2. Validate source adapter (up, has profile) → ResolveError otherwise.
3. Validate hotspot adapter (present, Wi-Fi capable) → ResolveError otherwise.
4. Proxy mode only: bind relay on 0.0.0.0:<relay_port>  → RelayBindFailed
5. Proxy mode only: add firewall allow rule for <subnet>:<port> (needs admin; warn if refused)
6. Configure access point (SSID/password/band); read the config back.
7. StartTetheringAsync → status must be Success; read state back.
8. Observe the AP interface (192.168.137.1) → record the actual hotspot adapter.
9. State = Running { clients, relay }. Log every step with timing.
```

### Stop

```
1. StopTetheringAsync → verify TetheringOperationalState is Off (retry once).
2. Proxy mode: stop relay, close its sockets.
3. Remove firewall rules the app owns (block list + relay allow).
4. State = Stopped. Log what was actually torn down.
```

Every step is read-back verified; the app never reports success from "the call returned".

---

## 5. State machine

```
Stopped ──Start──▶ Starting ──ok──▶ Running
   ▲                  │               │
   │               error              │
   │                  ▼               │
   └── Stop ◀── Stopping ◀──── Stop ──┘
                      ▲
                      └── Error (message, recovery hint)
```

`Starting`/`Stopping` are the only states that block input. `Error` always carries a cause and a
suggestion; it is never a bare "failed".

---

## 6. Failure taxonomy

| Code | When | UI |
|---|---|---|
| `NoProfileForAdapter` | VPN adapter has no connection profile | "That adapter isn't connected — start the VPN first." |
| `AdapterDown` | Selected adapter reports down | "Adapter is down." |
| `NotWifiCapable` | Hotspot adapter is not 802.11 | "Only Wi-Fi adapters can host the hotspot." |
| `ConfigureRejected` | SSID/password refused | Shows the name Windows actually applied. |
| `StartRejected(status)` | Tethering refused | Raw status + hint (driver, radio off). |
| `RelayBindFailed(port)` | Port taken | "Port N is in use — pick another." |
| `NotElevated` | Firewall/ICS requested without admin | Feature degrades, says why. |

---

## 7. UI contract

```
┌ rail ┬──────────────────────────────────────────────────────────────┐
│ VPN  │  Ready                    SOURCE                              │
│PROXY │  not sharing              [VPN adapter ▾]  or  PROXY host/port │
│      │                                                               │
│      │  ◉ dial        HOTSPOT                                        │
│      │                [Adapter ▾ (Auto)]   SSID  password  band      │
│      │                                                               │
│      │  [ Start sharing ]        clients · relay · state             │
└──────┴──────────────────────────────────────────────────────────────┘
```

- Mode switches what the SOURCE block shows; the SINK block never moves.
- Every control is keyboard reachable and shows a focus ring.
- Telemetry shows the **actual** hotspot adapter and relay address, not the requested one.
- A **Diagnostics** panel exposes the environment (adapters with GUIDs, profiles, tethering state,
  ICS capability, elevation) and the log, with copy.

---

## 8. Debugging

- **`--diagnose`** prints the full environment: adapters (GUID, kind, up, IPv4), WinRT profiles and
  their adapter IDs, tethering state, ICS capability, relay bind check, elevation.
- Every log line carries a timestamp and a level; steps log their raw API result and duration.
- `logs\aelivrya_<timestamp>.log` keeps the last 20 sessions.

---

## 9. Module map

```
core/
  net.rs        adapters (GUID, kind, up, IPv4), clients, elevation
  tethering.rs  profile/Adapter resolution, configure, start, stop, observation
  relay.rs      HTTP/CONNECT relay for proxy mode
  access.rs     device policy → firewall rules
  config.rs     persisted model (GUIDs, never names)
  logging.rs    ring buffer + session file
  update.rs     GitHub check, SHA-256, self-replace
ui.rs           chrome, rail, dial, source/sink form, telemetry, diagnostics
app.rs          state machine, actions, wiring
```

---

## 10. Non-goals

- Not a VPN client; it shares one that already runs.
- No tunnelling of its own, no traffic inspection, no analytics.
- No silent fallbacks: if the selected source cannot be resolved, the app stops and says why.
