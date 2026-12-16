//! HNetCfg — Internet Connection Sharing readiness probe.
//!
//! `HNetCfg.HNetShare` is late-bound (IDispatch), so its *properties* can be read by name. Its
//! collections cannot be walked the same way: `EnumEveryConnection` returns an **IEnumNetConnection**
//! (whose `Next` yields raw `INetConnection*`), not an `IEnumVARIANT`. Treating it as a variant
//! enumerator reads the pointer from the wrong offset and faults.
//!
//! Enabling a share therefore needs the typed interfaces (`INetSharingManager`,
//! `INetSharingConfiguration`, `INetConnection`) declared as vtables, which is deliberately not
//! attempted here: a half-correct vtable either crashes or silently mis-shares a machine's
//! networking. Until that exists, ICS is *reported* (available / installed) and sharing continues
//! through the WinRT tethering manager, which is verified end to end.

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
