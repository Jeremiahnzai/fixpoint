//! Known folders (`SHGetKnownFolderPath`): Program Files, AppData, Downloads… Read from
//! Windows rather than environment variables, which any program the user runs can change.
//! Windows' launch history also names programs by known-folder ID, so IDs are parsed too.

use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

#[allow(dead_code)] // filled in for Windows, not read back here
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: isize, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(p: *mut c_void);
}

pub(crate) const PROGRAM_FILES: &str = "{905E63B6-C1BF-494E-B29C-65B732D3D21A}";
pub(crate) const PROGRAM_FILES_X86: &str = "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}";
pub(crate) const PROGRAM_DATA: &str = "{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}";
pub(crate) const LOCAL_APP_DATA: &str = "{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}";
pub(crate) const ROAMING_APP_DATA: &str = "{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}";
pub(crate) const WINDOWS: &str = "{F38BF404-1D43-42F2-9305-67DE0B28FC23}";
pub(crate) const PROFILE: &str = "{5E6C858F-0E22-4760-9AFE-EA3317B67173}";
pub(crate) const USERS: &str = "{0762D272-C50A-4BB0-A382-697DCD729B80}";
pub(crate) const DOWNLOADS: &str = "{374DE290-123F-4565-9164-39C4925E467B}";
pub(crate) const DESKTOP: &str = "{B4BFCC3A-DB2C-424C-B029-7FE99A87C641}";
pub(crate) const VIDEOS: &str = "{18989B1D-99B5-455B-841C-AB7C74E4DDFC}";
pub(crate) const DOCUMENTS: &str = "{FDD39AD0-238F-46AF-ADB4-6C85480369C7}";

fn hex<T: TryFrom<u64>>(s: &str) -> Option<T> {
    u64::from_str_radix(s, 16).ok().and_then(|v| T::try_from(v).ok())
}

/// `{8-4-4-4-12}` → GUID, or `None` when it isn't one.
pub(crate) fn parse_guid(s: &str) -> Option<Guid> {
    let inner = s.strip_prefix('{')?.strip_suffix('}')?;
    let parts: Vec<&str> = inner.split('-').collect();
    let [a, b, c, d, e] = parts.as_slice() else { return None };
    if [a.len(), b.len(), c.len(), d.len(), e.len()] != [8, 4, 4, 4, 12] || !inner.bytes().all(|x| x.is_ascii_hexdigit() || x == b'-') {
        return None;
    }
    let mut data4 = [0u8; 8];
    let tail = format!("{d}{e}");
    for (i, slot) in data4.iter_mut().enumerate() {
        *slot = hex(&tail[i * 2..i * 2 + 2])?;
    }
    Some(Guid { data1: hex(a)?, data2: hex(b)?, data3: hex(c)?, data4 })
}

/// A known folder's path, or `None` when Windows has none for this user (or the ID is bad).
pub(crate) fn folder(id: &str) -> Option<PathBuf> {
    let guid = parse_guid(id)?;
    let mut out: *mut u16 = std::ptr::null_mut();
    // SAFETY: a valid GUID pointer and out pointer; the returned buffer is freed below.
    let hr = unsafe { SHGetKnownFolderPath(&guid, 0, 0, &mut out) };
    if out.is_null() {
        return None;
    }
    // SAFETY: on success `out` is a NUL-terminated string Windows allocated.
    let path = unsafe {
        let len = (0..).take_while(|&i| *out.add(i) != 0).count();
        std::ffi::OsString::from_wide(std::slice::from_raw_parts(out, len))
    };
    // SAFETY: freeing the buffer Windows allocated for us, once (also on failure, as documented).
    unsafe { CoTaskMemFree(out.cast()) };
    (hr >= 0 && !path.is_empty()).then(|| PathBuf::from(path))
}

/// Paths Windows' launch history writes as `{known-folder-id}\rest`, made absolute.
pub(crate) fn expand(path: &str) -> Option<String> {
    let Some(rest) = path.strip_prefix('{') else { return Some(path.to_owned()) };
    let close = rest.find('}')?;
    let base = folder(&path[..close + 2])?;
    let tail = rest[close + 1..].trim_start_matches('\\');
    Some(if tail.is_empty() { base.to_string_lossy().into_owned() } else { format!("{}\\{tail}", base.to_string_lossy()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_parse_strictly() {
        let g = parse_guid(PROGRAM_FILES_X86).unwrap();
        assert_eq!(g.data1, 0x7C5A_40EF);
        assert_eq!(g.data2, 0xA0FB);
        assert_eq!(g.data4, [0x87, 0x4A, 0xC0, 0xF2, 0xE0, 0xB9, 0xFA, 0x8E]);
        for bad in ["", "{}", "7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8}", "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8Z}"] {
            assert!(parse_guid(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn reads_folders_windows_always_has() {
        for id in [PROGRAM_FILES, PROGRAM_DATA, LOCAL_APP_DATA, WINDOWS, PROFILE] {
            let p = folder(id).unwrap_or_else(|| panic!("{id}"));
            assert!(p.is_absolute() && p.is_dir(), "{}", p.display());
        }
        let win = folder(WINDOWS).unwrap();
        let notepad = expand("{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\notepad.exe").unwrap();
        assert_eq!(notepad, format!("{}\\notepad.exe", win.display()));
        assert_eq!(expand(r"C:\Tools\x.exe").as_deref(), Some(r"C:\Tools\x.exe"));
        assert!(expand("{not-a-guid}\\x.exe").is_none());
    }
}
