//! The OS's own verdict on internet access, via `GetNetworkConnectivityHint` (iphlpapi,
//! Windows 10 2004+). Looked up at run time so older builds still start; there it reports
//! "not supported" instead of guessing (H8).

use std::ffi::c_void;

use fp_model::Availability;

use super::ffi::wide;
use crate::Connectivity;

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

/// `NL_NETWORK_CONNECTIVITY_HINT` (nldef.h).
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct Hint {
    level: i32,
    cost: i32,
    approaching_data_limit: u8,
    over_data_limit: u8,
    roaming: u8,
}

type HintFn = unsafe extern "system" fn(*mut Hint) -> u32;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
    fn FreeLibrary(module: isize) -> i32;
}

/// `NL_NETWORK_CONNECTIVITY_LEVEL_HINT`: 0 unknown, 1 none, 2 local, 3 internet,
/// 4 constrained (captive portal), 5 hidden.
pub(crate) fn classify(level: i32) -> Option<Connectivity> {
    match level {
        1 => Some(Connectivity::None),
        2 => Some(Connectivity::LocalOnly),
        3 => Some(Connectivity::Internet),
        4 => Some(Connectivity::Constrained),
        _ => None,
    }
}

/// Whether this PC reaches the internet, as Windows judges it.
pub fn connectivity() -> Availability<Connectivity> {
    let lib = wide("iphlpapi.dll");
    // SAFETY: the module handle is checked and released; the export's signature is
    // `NETIO_STATUS GetNetworkConnectivityHint(NL_NETWORK_CONNECTIVITY_HINT*)` (netioapi.h).
    let level = unsafe {
        let module = LoadLibraryExW(lib.as_ptr(), 0, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if module == 0 {
            return Availability::Error("The network helper library couldn't be loaded".into());
        }
        let f = GetProcAddress(module, c"GetNetworkConnectivityHint".as_ptr().cast());
        let out = if f.is_null() {
            None
        } else {
            let f = std::mem::transmute::<*mut c_void, HintFn>(f);
            let mut h = Hint::default();
            Some((f(&mut h) == 0).then_some(h.level))
        };
        FreeLibrary(module);
        out
    };
    match level {
        None => Availability::not_supported("This Windows version doesn't report connectivity (needs Windows 10 2004 or later)"),
        Some(None) => Availability::Error("Windows didn't report connectivity".into()),
        Some(Some(l)) => {
            classify(l).map_or_else(|| Availability::Error("Windows hasn't decided on connectivity yet".into()), Availability::Value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!(classify(3), Some(Connectivity::Internet));
        assert_eq!(classify(4), Some(Connectivity::Constrained));
        assert_eq!(classify(0), None);
        assert_eq!(classify(5), None);
    }

    #[test]
    fn reads_this_pc() {
        let c = connectivity();
        assert!(c.is_available() || matches!(c, Availability::Error(_)), "{c:?}");
    }
}
