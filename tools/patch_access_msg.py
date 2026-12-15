import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\core\access.rs"
text = io.open(path, encoding="utf-8").read()

old = """fn firewall() -> Result<(INetFwPolicy2, INetFwRules), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let policy: INetFwPolicy2 =
            CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let rules = policy.Rules().map_err(|e| e.to_string())?;
        Ok((policy, rules))
    }
}"""

new = """fn firewall() -> Result<(INetFwPolicy2, INetFwRules), String> {
    const E_ACCESSDENIED: u32 = 0x8007_0005;

    let denied = || {
        "NotElevated: firewall rules need administrator rights (restart Aelivrya as admin)"
            .to_string()
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_ALL)
            .map_err(|e| {
                if e.code().0 as u32 == E_ACCESSDENIED {
                    denied()
                } else {
                    format!("firewall unavailable: {e}")
                }
            })?;
        let rules = policy.Rules().map_err(|e| {
            if e.code().0 as u32 == E_ACCESSDENIED {
                denied()
            } else {
                format!("firewall rules unavailable: {e}")
            }
        })?;
        Ok((policy, rules))
    }
}"""

if old not in text:
    raise SystemExit("anchor missing")
text = text.replace(old, new, 1)
io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("access.rs: clearer NotElevated message")
