import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\core\access.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:60])
    text = text.replace(old, new, 1)


sub(
    "fn firewall() -> Result<(INetFwPolicy2, INetFwRules), String> {",
    """/// COM reports access denial as a bare HRESULT, and the message Windows attaches to it
/// ("Fast Cache data not found") means nothing to a user. Translate once, here.
fn friendly(message: String) -> String {
    if message.contains("0x80070005") || message.contains("Access is denied") {
        "NotElevated: firewall rules need administrator rights (restart Aelivrya as admin)"
            .to_string()
    } else {
        message
    }
}

fn firewall() -> Result<(INetFwPolicy2, INetFwRules), String> {""",
)

# route the three public entry points through `friendly`
sub(
    """pub fn apply(blocked: &[Blocked], previously_blocked: &[String]) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
    """pub fn apply(blocked: &[Blocked], previously_blocked: &[String]) -> Result<(), String> {
    apply_inner(blocked, previously_blocked).map_err(friendly)
}

fn apply_inner(blocked: &[Blocked], previously_blocked: &[String]) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
)

sub(
    """pub fn clear(ips: &[String]) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
    """pub fn clear(ips: &[String]) -> Result<(), String> {
    clear_inner(ips).map_err(friendly)
}

fn clear_inner(ips: &[String]) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
)

sub(
    """pub fn allow_relay(port: u16) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
    """pub fn allow_relay(port: u16) -> Result<(), String> {
    allow_relay_inner(port).map_err(friendly)
}

fn allow_relay_inner(port: u16) -> Result<(), String> {
    let (_policy, rules) = firewall()?;""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("access.rs: friendly() on all entry points")
