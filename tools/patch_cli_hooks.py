import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\main.rs"
text = io.open(path, encoding="utf-8").read()

anchor = '    if args.iter().any(|arg| arg == "--start") {'
if anchor not in text:
    raise SystemExit("anchor missing")

hooks = '''    if args.iter().any(|arg| arg == "--fw-apply") {
        let blocked = vec![crate::core::access::Blocked {
            ip: "192.168.137.77".into(),
            mac: "AA:BB:CC:DD:EE:77".into(),
            reason: "self-test".into(),
        }];
        match crate::core::access::apply(&blocked, &[]) {
            Ok(()) => println!("firewall apply: ok (rule Aelivrya Block 192.168.137.77)"),
            Err(message) => println!("firewall apply failed: {message}"),
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--fw-clear") {
        match crate::core::access::clear(&["192.168.137.77".to_string()]) {
            Ok(()) => println!("firewall clear: ok"),
            Err(message) => println!("firewall clear failed: {message}"),
        }
        return Ok(());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--relay-rule") {
        let port: u16 = args
            .get(index + 1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(8888);
        match crate::core::access::allow_relay(port) {
            Ok(()) => println!("relay allow rule for {port}: ok"),
            Err(message) => println!("relay allow rule for {port} failed: {message}"),
        }
        return Ok(());
    }
'''

text = text.replace(anchor, hooks + anchor, 1)
io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("cli hooks added")
