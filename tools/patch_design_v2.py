import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\docs\DESIGN.md"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:60])
    text = text.replace(old, new, 1)


# --- sink resolution now fails instead of merely reporting -------------------
sub(
    """2. If the user picked one but no profile exists → start with `CreateFromConnectionProfile` and
   **verify by observation**: after start, the AP interface is the adapter holding
   `192.168.137.1`. If that is not the requested adapter, the UI says so explicitly instead of
   pretending the choice took effect.
3. Auto → same as (2) without a request to check against.""",
    """2. If the user picked one but no profile exists → start with `CreateFromConnectionProfile`, then
   **verify by observation**: the AP interface is the adapter holding `192.168.137.1`. If that is
   not the requested adapter, the hotspot is **stopped** and Start fails with
   `HotspotAdapterMismatch`, the two adapter names and suggestions. A chosen sink is a promise,
   not a hint.
3. Auto → start and record whichever adapter receives the gateway address; nothing to compare.""",
)

# --- policy gains kicked ----------------------------------------------------
sub(
    """    whitelist: Vec<Mac>,     // normalised AA:BB:CC:DD:EE:FF
    banned: Vec<Mac>,
}""",
    """    whitelist: Vec<Mac>,     // normalised AA:BB:CC:DD:EE:FF
    banned: Vec<Mac>,        // persisted
    kicked: Vec<Mac>,        // in-memory, cleared when the device leaves
}""",
)

sub(
    """| 1 | MAC is banned | block `banned` — a ban always wins |
| 2 | whitelist mode and MAC not listed | block `not allowed` |""",
    """| 1 | MAC is banned | block `banned` — a ban always wins |
| 2 | MAC is kicked | block `kicked` — until the device leaves |
| 3 | whitelist mode and MAC not listed | block `not allowed` |""",
)

sub(
    "| 3 | limit reached by already-allowed clients | block `over the limit` |",
    "| 4 | limit reached by already-allowed clients | block `over the limit` |",
)

sub(
    """| **Ban** | Adds the MAC to `banned`, re-evaluates, blocks its current IP | yes |
| **Allow** | Removes the MAC from `banned` | yes |""",
    """| **Kick** | Blocks the device until it leaves; forgotten once it is gone | no |
| **Ban** | Adds the MAC to `banned`, blocks now and after every rejoin | yes |
| **Allow** | Clears the MAC from `kicked` and `banned` | yes |""",
)

# --- traffic section --------------------------------------------------------
sub(
    "## 8. UI contract",
    """## 7.5 Traffic

Windows exposes byte counters **per interface** (`GetIfTable2`: `InOctets` / `OutOctets`), not per
client. The app therefore reports:

| Figure | Source | Honest? |
|---|---|---|
| Total downloaded / uploaded | hotspot interface counters | yes |
| Current rate (B/s) | sampled deltas, 0.25 s minimum window | yes |
| 90-second sparkline | in-memory history | yes |
| **Per-device traffic** | not available from the OS | **not shown**, and the UI says why |

Per-client accounting would need a WFP callout or packet capture; inventing numbers is not an
option.

## 8. UI contract""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("DESIGN.md updated")
