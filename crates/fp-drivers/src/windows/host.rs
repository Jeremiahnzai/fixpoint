//! This PC's processor architecture, Windows version, build and edition type, for the
//! architecture and OS-build checks.

use std::ffi::c_void;

use windows::Win32::System::SystemInformation::{
    GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM, PROCESSOR_ARCHITECTURE_ARM64,
    PROCESSOR_ARCHITECTURE_INTEL, SYSTEM_INFO,
};

use super::wide;
use crate::inf::{Arch, Host};

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, ty: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
}

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
const RRF_RT_REG_SZ: u32 = 0x2;
const RRF_RT_REG_DWORD: u32 = 0x10;
const CURRENT_VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

fn reg_dword(sub: &str, name: &str) -> Option<u32> {
    let (sub, name) = (wide(sub), wide(name));
    let mut v = 0u32;
    let mut len = 4u32;
    // SAFETY: valid NUL-terminated strings; `v` holds the 4 bytes `len` allows.
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, sub.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut v as *mut u32).cast(), &mut len)
    };
    (r == 0).then_some(v)
}

fn reg_string(sub: &str, name: &str) -> Option<String> {
    let (sub, name) = (wide(sub), wide(name));
    let mut buf = [0u16; 128];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: valid NUL-terminated strings; `buf` holds the `len` bytes passed.
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, sub.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    if r != 0 {
        return None;
    }
    let chars = (len as usize / 2).min(buf.len());
    let end = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn native_arch() -> Option<Arch> {
    let mut si = SYSTEM_INFO::default();
    // SAFETY: `si` is a valid out-parameter; the call can't fail.
    let arch = unsafe {
        GetNativeSystemInfo(&mut si);
        si.Anonymous.Anonymous.wProcessorArchitecture
    };
    match arch {
        PROCESSOR_ARCHITECTURE_AMD64 => Some(Arch::Amd64),
        PROCESSOR_ARCHITECTURE_ARM64 => Some(Arch::Arm64),
        PROCESSOR_ARCHITECTURE_INTEL => Some(Arch::X86),
        PROCESSOR_ARCHITECTURE_ARM => Some(Arch::Arm),
        _ => None,
    }
}

/// This PC, as the architecture and OS-build checks need it.
pub fn current() -> Result<Host, String> {
    let arch = native_arch().ok_or("This PC's processor type isn't one Windows drivers are built for")?;
    let build = reg_string(CURRENT_VERSION, "CurrentBuildNumber")
        .and_then(|b| b.trim().parse().ok())
        .ok_or("This PC's Windows build couldn't be read")?;
    let product_type = match reg_string(r"SYSTEM\CurrentControlSet\Control\ProductOptions", "ProductType").as_deref() {
        Some("LanmanNT") => 2,
        Some("ServerNT") => 3,
        _ => 1,
    };
    Ok(Host {
        arch,
        major: reg_dword(CURRENT_VERSION, "CurrentMajorVersionNumber").unwrap_or(10),
        minor: reg_dword(CURRENT_VERSION, "CurrentMinorVersionNumber").unwrap_or(0),
        build,
        product_type,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_this_pc() {
        let h = super::current().unwrap();
        assert!(h.major >= 10 && h.build >= 10_240, "{h:?}");
    }
}
