//! HNetCfg — Internet Connection Sharing readiness probe.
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

use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSIDFromProgID, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    DISPATCH_PROPERTYGET, DISPPARAMS, IDispatch,
};
use windows::Win32::System::Variant::{VariantClear, VariantToBoolean, VARIANT};

pub const PROG_ID: &str = "HNetCfg.HNetShare.1";

fn manager() -> Result<IDispatch, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let clsid = CLSIDFromProgID(&HSTRING::from(PROG_ID))
            .map_err(|e| format!("HNetCfg ProgID: {e}"))?;
        let object: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_ALL).map_err(|error| {
            if error.code().0 as u32 == 0x8007_0005 {
                "NotElevated: ICS needs administrator rights".to_string()
            } else {
                format!("HNetCfg is not available: {error}")
            }
        })?;
        Ok(object)
    }
}

fn get_bool(object: &IDispatch, name: &str) -> Result<bool, String> {
    let wide = HSTRING::from(name);
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0i32;
    unsafe {
        object
            .GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0, &mut id)
            .map_err(|e| format!("{name}: {e}"))?;
    }

    let mut result = VARIANT::default();
    let params = DISPPARAMS::default();
    unsafe {
        object
            .Invoke(
                id,
                &GUID::zeroed(),
                0,
                DISPATCH_PROPERTYGET,
                &params,
                Some(&mut result),
                None,
                None,
            )
            .map_err(|e| format!("{name}: {e}"))?;
        let value = VariantToBoolean(&result).map_err(|e| format!("{name}: {e}"))?;
        let _ = VariantClear(&mut result);
        Ok(value.as_bool())
    }
}

/// True when the Internet Connection Sharing feature is visible to this process.
///
/// This is permission-sensitive: unelevated it reports `False`, which does **not** mean ICS is
/// missing from the machine.
pub fn sharing_installed() -> Result<bool, String> {
    get_bool(&manager()?, "SharingInstalled")
}

#[derive(Clone, Debug, Default)]
pub struct Capabilities {
    pub available: bool,
    pub sharing_installed: bool,
    pub detail: String,
}

pub fn capabilities() -> Capabilities {
    match manager() {
        Ok(object) => match get_bool(&object, "SharingInstalled") {
            Ok(installed) => Capabilities {
                available: true,
                sharing_installed: installed,
                detail: if installed {
                    "HNetCfg reachable; ICS available".into()
                } else {
                    "HNetCfg reachable; ICS not visible to this process (needs admin)".into()
                },
            },
            Err(message) => Capabilities {
                available: true,
                sharing_installed: false,
                detail: message,
            },
        },
        Err(message) => Capabilities {
            available: false,
            sharing_installed: false,
            detail: message,
        },
    }
}
