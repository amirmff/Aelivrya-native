import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\main.rs"
text = io.open(path, encoding="utf-8").read()

anchor = '    if args.iter().any(|arg| arg == "--fw-apply") {'
if anchor not in text:
    raise SystemExit("anchor missing")

hooks = '''    if args.iter().any(|arg| arg == "--ics-connections") {
        match crate::core::ics::connections() {
            Ok(list) => {
                println!("connections: {}", list.len());
                for connection in list {
                    println!("  {}", connection.name);
                }
            }
            Err(message) => println!("enumeration failed: {message}"),
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--ics-report") {
        match crate::core::ics::report() {
            Ok(list) => {
                for state in list {
                    println!(
                        "  {:<40} enabled={:<5} kind={}",
                        state.name, state.enabled, state.kind
                    );
                }
            }
            Err(message) => println!("report failed: {message}"),
        }
        return Ok(());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--ics-share") {
        let public = args.get(index + 1).cloned().unwrap_or_default();
        let private = args.get(index + 2).cloned().unwrap_or_default();
        match crate::core::ics::share(&public, &private) {
            Ok(message) => println!("ics share: {message}"),
            Err(message) => println!("ics share failed: {message}"),
        }
        return Ok(());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--ics-unshare") {
        let names: Vec<String> = args[index + 1..].to_vec();
        match crate::core::ics::unshare(&names) {
            Ok(count) => println!("ics unshare: cleared {count}"),
            Err(message) => println!("ics unshare failed: {message}"),
        }
        return Ok(());
    }
'''

text = text.replace(anchor, hooks + anchor, 1)
io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ics cli added")
