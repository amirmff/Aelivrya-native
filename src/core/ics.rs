//! HNetCfg — the COM automation object Windows exposes for Internet Connection Sharing.
//!
//! `HNetCfg.HNetShare` is a late-bound (IDispatch) object, so this talks to it by name rather
//! than by a generated interface: resolve the ProgID, ask for member ids, invoke. That keeps the
//! code honest about what it calls and avoids hard-coding a vtable that differs between builds.
//!
//! Status: the manager and its capabilities are queried here. Enabling a share is deliberately
//! *not* wired into the sharing path yet — the WinRT tethering manager already routes clients
//! through the VPN adapter, and a wrong ICS pair can leave a machine unable to reach the network.
//! It will be added as an explicit fallback mode once it can be tested end to end.

use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED, DISPPARAMS, IDispatch,
    DISPATCH_PROPERTYGET,
};
use windows::Win32::System::Variant::{VariantToBoolean, VARIANT};

pub const PROG_ID: &str = "HNetCfg.HNetShare.1";

fn manager() -> Result<IDispatch, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let clsid = CLSIDFromProgIDString()?;
        let object: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_ALL)
            .map_err(|e| format!("HNetCfg is not available: {e}"))?;
        Ok(object)
    }
}

unsafe fn CLSIDFromProgIDString() -> Result<GUID, String> {
    use windows::Win32::System::Com::CLSIDFromProgID;
    CLSIDFromProgID(&HSTRING::from(PROG_ID)).map_err(|e| format!("HNetCfg ProgID: {e}"))
}

fn member_id(object: &IDispatch, name: &str) -> Result<i32, String> {
    let wide = HSTRING::from(name);
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0i32;
    unsafe {
        object
            .GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0, &mut id)
            .map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(id)
}

fn get_bool(object: &IDispatch, name: &str) -> Result<bool, String> {
    let id = member_id(object, name)?;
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
        Ok(value.as_bool())
    }
}

/// True when the Internet Connection Sharing service/feature is present on this machine.
pub fn sharing_installed() -> Result<bool, String> {
    get_bool(&manager()?, "SharingInstalled")
}

/// Cheap capability probe for `--probe` and for the UI to decide which modes to offer.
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
                detail: "HNetCfg.HNetShare reachable".into(),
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
