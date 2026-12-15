import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\app.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:60])
    text = text.replace(old, new, 1)


sub("use crate::core::relay::Relay;", "use crate::core::relay::Relay;\nuse crate::core::traffic::Meter;")

sub("    pub blocked_ips: Vec<String>,", "    pub blocked_ips: Vec<String>,\n    pub kicked: Vec<String>,\n    pub meter: Meter,\n    pub traffic_open: bool,")

sub("            blocked_ips: Vec::new(),", "            blocked_ips: Vec::new(),\n            kicked: Vec::new(),\n            meter: Meter::new(),\n            traffic_open: false,")

sub(
    "            whitelist: access::parse_list(&self.cfg.whitelist_macs),\n            banned: access::parse_list(&self.cfg.banned_macs),\n        }\n    }",
    "            whitelist: access::parse_list(&self.cfg.whitelist_macs),\n            banned: access::parse_list(&self.cfg.banned_macs),\n            kicked: self.kicked.clone(),\n        }\n    }",
)

sub(
    "    pub fn allow(&mut self, mac: &str) {\n        let mac = access::normalise_mac(mac);",
    """    /// Kick: block until the device leaves. Not remembered across sessions.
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
        self.kicked.retain(|entry| entry != &mac);""",
)

sub(
    "        if self.sharing.is_running() && self.last_enforce.elapsed() > Duration::from_secs(3) {",
    """        // Traffic: totals/rates for the hotspot interface (Windows exposes no per-client counters).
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

        if self.sharing.is_running() && self.last_enforce.elapsed() > Duration::from_secs(3) {""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("app.rs patched")
