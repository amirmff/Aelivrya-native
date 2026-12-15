//! Native Windows networking: adapter enumeration and hotspot client discovery.
//!
//! Both use IP Helper directly (`GetAdaptersAddresses`, `GetIpNetTable`) instead of shelling
//! out, which is what made the Python build take a minute to start.

use std::ffi::c_void;

use windows::core::PWSTR;
use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GetIpNetTable, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH, MIB_IPNETTABLE,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AdapterKind {
    Wlan,
    Ethernet,
    Vpn,
    Virtual,
    Other,
}

impl AdapterKind {
    fn from_if_type(if_type: u32) -> Self {
        match if_type {
            6 => Self::Ethernet,
            71 => Self::Wlan,
            23 | 131 => Self::Vpn,
            24 | 53 => Self::Virtual,
            _ => Self::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Wlan => "wi-fi",
            Self::Ethernet => "ethernet",
            Self::Vpn => "vpn",
            Self::Virtual => "virtual",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Adapter {
    pub name: String,
    pub description: String,
    pub up: bool,
    pub kind: AdapterKind,
    pub ipv4: Option<String>,
}

impl Adapter {
    pub fn display(&self) -> String {
        let dot = if self.up { "\u{25cf}" } else { "\u{25cb}" };
        format!("{dot} {} [{}]", self.name, if self.up { "Up" } else { "Down" })
    }
}

fn wide(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { ptr.to_string() }.unwrap_or_default()
}

/// Query every adapter, with its IPv4 address and up/down state.
pub fn adapters() -> Vec<Adapter> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u64>;

    loop {
        buffer = vec![0u64; (size as usize).div_ceil(8)];
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut size,
            )
        };
        if rc == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        if rc != 0 {
            return Vec::new();
        }
        break;
    }

    let mut out = Vec::new();
    let mut cursor = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;

    while !cursor.is_null() {
        let entry = unsafe { &*cursor };
        let mut ipv4 = None;

        let mut unicast = entry.FirstUnicastAddress;
        while !unicast.is_null() {
            let address = unsafe { &*unicast };
            let sockaddr = address.Address.lpSockaddr;
            if !sockaddr.is_null() {
                let family = unsafe { (*sockaddr).sa_family };
                if family == AF_INET {
                    let v4 = unsafe { &*(sockaddr as *const SOCKADDR_IN) };
                    let raw = unsafe { v4.sin_addr.S_un.S_addr };
                    ipv4 = Some(std::net::Ipv4Addr::from(raw.to_ne_bytes()).to_string());
                    break;
                }
            }
            unicast = address.Next;
        }

        out.push(Adapter {
            name: wide(entry.FriendlyName),
            description: wide(entry.Description),
            up: entry.OperStatus == IfOperStatusUp,
            kind: AdapterKind::from_if_type(entry.IfType),
            ipv4,
        });

        cursor = entry.Next;
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[derive(Clone, Debug)]
pub struct Client {
    pub ip: String,
    pub mac: String,
}

/// Neighbours on the hotspot subnet — Windows has no client-list API above ARP.
pub fn clients(subnet_prefix: &str) -> Vec<Client> {
    let mut size: u32 = 0;
    unsafe {
        GetIpNetTable(None, &mut size, false);
    }
    if size == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u64; (size as usize).div_ceil(8) + 8];
    let rc = unsafe {
        GetIpNetTable(
            Some(buffer.as_mut_ptr() as *mut MIB_IPNETTABLE),
            &mut size,
            false,
        )
    };
    if rc != 0 {
        return Vec::new();
    }

    let table = unsafe { &*(buffer.as_ptr() as *const MIB_IPNETTABLE) };
    let rows = unsafe {
        std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize)
    };

    let mut out = Vec::new();
    for row in rows {
        let ip = std::net::Ipv4Addr::from(row.dwAddr.to_ne_bytes()).to_string();
        if ip == "0.0.0.0" || !ip.starts_with(subnet_prefix) {
            continue;
        }
        let len = (row.dwPhysAddrLen as usize).min(8);
        if len < 6 {
            continue;
        }
        let mac = row.bPhysAddr[..len]
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        if mac == "00:00:00:00:00:00" {
            continue;
        }
        out.push(Client { ip, mac });
    }

    out.sort_by_key(|c| {
        c.ip.split('.')
            .filter_map(|p| p.parse::<u32>().ok())
            .collect::<Vec<_>>()
    });
    out
}

/// True when the process token is elevated — ICS and the hotspot require it.
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
        .is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}
