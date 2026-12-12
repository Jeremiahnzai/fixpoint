//! Windows: the Windows Update source (search in the app, download in the elevated
//! helper), catalog hashes and signatures, protected staging folders, and the target
//! device's properties read straight from Configuration Manager.

pub mod devnode;
pub mod host;
pub mod package;
pub mod staging;
pub mod trust;
pub mod wua;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// A NUL-terminated UTF-16 copy of `s`.
pub(crate) fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}

/// HRESULTs that mean the service couldn't be reached (no network, proxy, DNS, TLS).
pub(crate) fn is_network_error(hr: u32) -> bool {
    // WU_E_PT_* (protocol talker) and the WinINet / WinHTTP range.
    (0x8024_4000..=0x8024_4FFF).contains(&hr) || (0x8007_2EE0..=0x8007_2F8F).contains(&hr)
}
