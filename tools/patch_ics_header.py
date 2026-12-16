import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\core\ics.rs"
text = io.open(path, encoding="utf-8").read()

start = text.index("//! HNetCfg")
end = text.index("use windows::core::")
header = '''//! HNetCfg — Internet Connection Sharing readiness probe.
//!
//! ## What is known (measured on Windows 10, elevated)
//!
//! * `HNetCfg.HNetShare` is late-bound, so its properties (`SharingInstalled`) read fine by name.
//! * `EnumEveryConnection` returns an automation **collection** (`VT_DISPATCH`), not an enumerator.
//! * That collection exposes `_NewEnum` (DISPID -4) and `Count`.
//! * `_NewEnum` returns a real **IEnumVARIANT** (`VT_UNKNOWN`); walking it yields one element per
//!   connection, each a `VT_UNKNOWN` that does **not** support `IDispatch`.
//! * Calling `INetConnection::GetProperties` (vtable slot 7, per `netcon.h`) on those elements
//!   returns `RPC_E_WRONG_THREAD` (0x8001010E) on an STA thread and `E_NOINTERFACE` (0x80004002)
//!   on an MTA thread.
//!
//! That last result is the blocker: the connection objects are cross-apartment proxies, so a
//! correct implementation needs a **dedicated STA thread with a message pump** (or Global Interface
//! Table marshalling) around the whole sequence — not just the right vtables. Calling raw slots
//! from the wrong apartment is how the earlier attempt produced an access violation
//! (0xC0000005), which is why this module deliberately stops at *reporting*.
//!
//! Sharing itself is not blocked by any of this: it runs through the WinRT tethering manager and is
//! verified end to end (start, SSID applied, clients, stop).

'''
text = header + text[end:]
io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("header documents the apartment finding")
