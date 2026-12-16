import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\main.rs"
text = io.open(path, encoding="utf-8").read()

start = text.find('    if args.iter().any(|arg| arg == "--ics-connections") {')
end = text.find('    if args.iter().any(|arg| arg == "--fw-apply") {')
if start < 0 or end < 0:
    raise SystemExit("anchors missing")

replacement = '''    if args.iter().any(|arg| arg == "--ics-connections") {
        // Deliberately reported rather than attempted: EnumEveryConnection yields an
        // IEnumNetConnection, and walking it needs typed vtables (see core/ics.rs).
        let caps = crate::core::ics::capabilities();
        println!(
            "available={} sharing_installed={} ({})",
            caps.available, caps.sharing_installed, caps.detail
        );
        println!("connection enumeration is not implemented (needs typed INetSharingManager)");
        return Ok(());
    }

'''

text = text[:start] + replacement + text[end:]
io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ics cli reduced to a safe probe")
