//! Shell calls for Cleanup: move one item to the Recycle Bin, read or empty the Recycle Bin,
//! and show a file in its folder. No process is started for any of these.
//!
//! Recycling uses `FOF_ALLOWUNDO` with `FOF_WANTNUKEWARNING`: if an item is too big for the
//! Recycle Bin, Windows asks before deleting it permanently instead of doing it silently.

use std::ffi::c_void;
use std::path::Path;

use fp_model::{Availability, RecycleBinInfo, RecycleOutcome};

use super::ffi::wide;

const FO_DELETE: u32 = 3;
const FOF_SILENT: u16 = 0x0004;
const FOF_NOCONFIRMATION: u16 = 0x0010;
const FOF_ALLOWUNDO: u16 = 0x0040;
const FOF_NOERRORUI: u16 = 0x0400;
const FOF_WANTNUKEWARNING: u16 = 0x4000;
const SHERB_NOCONFIRMATION: u32 = 0x1;
const SHERB_NOPROGRESSUI: u32 = 0x2;
const SHERB_NOSOUND: u32 = 0x4;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

/// `SHFILEOPSTRUCTW`. shellapi.h packs it to 1 byte on 32-bit Windows only.
#[allow(dead_code)] // filled in for Windows, not read back here
#[cfg_attr(target_pointer_width = "64", repr(C))]
#[cfg_attr(target_pointer_width = "32", repr(C, packed))]
struct FileOp {
    hwnd: isize,
    func: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    aborted: i32,
    mappings: *mut c_void,
    title: *const u16,
}

/// `SHQUERYRBINFO`, same packing rule.
#[allow(dead_code)] // filled in for Windows, not read back here
#[cfg_attr(target_pointer_width = "64", repr(C))]
#[cfg_attr(target_pointer_width = "32", repr(C, packed))]
struct BinInfo {
    size: u32,
    bytes: i64,
    items: i64,
}

#[link(name = "shell32")]
extern "system" {
    fn SHFileOperationW(op: *mut FileOp) -> i32;
    fn SHQueryRecycleBinW(root: *const u16, info: *mut BinInfo) -> i32;
    fn SHEmptyRecycleBinW(hwnd: isize, root: *const u16, flags: u32) -> i32;
    fn ILCreateFromPathW(path: *const u16) -> *mut c_void;
    fn ILFree(pidl: *mut c_void);
    fn SHOpenFolderAndSelectItems(folder: *const c_void, count: u32, items: *const *const c_void, flags: u32) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    fn CoUninitialize();
}

/// COM for this thread while the guard lives (the shell calls want an STA).
struct Com(bool);

impl Com {
    fn init() -> Self {
        // SAFETY: plain COM initialisation; balanced in `drop` only when it succeeded.
        Self(unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) } >= 0)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful CoInitializeEx above, on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Moves a file or folder to the Recycle Bin and checks that it left its place.
pub(crate) fn recycle(path: &Path) -> RecycleOutcome {
    if std::fs::symlink_metadata(path).is_err() {
        return RecycleOutcome::Missing;
    }
    let _com = Com::init();
    // A list of paths, each NUL-terminated, ending with an extra NUL.
    let mut from = wide(path.as_os_str());
    from.push(0);
    let mut op = FileOp {
        hwnd: 0,
        func: FO_DELETE,
        from: from.as_ptr(),
        to: std::ptr::null(),
        flags: FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI,
        aborted: 0,
        mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    // SAFETY: `op` and the double-NUL-terminated `from` outlive the synchronous call.
    let code = unsafe { SHFileOperationW(&mut op) };
    let aborted = op.aborted;
    if aborted != 0 {
        return RecycleOutcome::Declined;
    }
    if code != 0 {
        return RecycleOutcome::Failed { reason: format!("Windows couldn't move it (error 0x{code:X}). A program may have it open.") };
    }
    if path.exists() {
        RecycleOutcome::Failed { reason: "Windows reported success, but it's still there.".into() }
    } else {
        RecycleOutcome::Recycled
    }
}

/// What's in the Recycle Bin on every drive.
pub(crate) fn recycle_bin() -> Availability<RecycleBinInfo> {
    let mut info = BinInfo { size: std::mem::size_of::<BinInfo>() as u32, bytes: 0, items: 0 };
    // SAFETY: `info` is sized as the API expects; a null root means all drives.
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr < 0 {
        return Availability::Error(format!("The Recycle Bin couldn't be read (0x{hr:08X})"));
    }
    let (bytes, items) = (info.bytes, info.items);
    Availability::Value(RecycleBinInfo { bytes: bytes as f64, items: items as f64 })
}

/// Empties the Recycle Bin on every drive. The UI has already asked the user.
pub(crate) fn empty_recycle_bin() -> Result<(), String> {
    let _com = Com::init();
    // SAFETY: no window, all drives, flags only.
    let hr = unsafe { SHEmptyRecycleBinW(0, std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    let empty = matches!(recycle_bin(), Availability::Value(RecycleBinInfo { items, .. }) if items == 0.0);
    if hr >= 0 || empty {
        Ok(())
    } else {
        Err(format!("Windows couldn't empty the Recycle Bin (0x{hr:08X})"))
    }
}

/// Opens File Explorer at the item's folder with the item selected.
pub(crate) fn show_in_folder(path: &Path) -> Result<(), String> {
    let _com = Com::init();
    let w = wide(path.as_os_str());
    // SAFETY: NUL-terminated path; the PIDL is freed below.
    let pidl = unsafe { ILCreateFromPathW(w.as_ptr()) };
    if pidl.is_null() {
        return Err("That item isn't there any more".into());
    }
    // SAFETY: a valid PIDL; no child items, so the folder opens with this item selected.
    let hr = unsafe { SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0) };
    // SAFETY: freeing the PIDL ILCreateFromPathW allocated, once.
    unsafe { ILFree(pidl) };
    if hr >= 0 {
        Ok(())
    } else {
        Err(format!("File Explorer couldn't open it (0x{hr:08X})"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structs_match_the_win64_headers() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<FileOp>(), 56);
            assert_eq!(std::mem::size_of::<BinInfo>(), 24);
        }
    }

    #[test]
    fn recycle_bin_is_readable_and_missing_files_are_reported() {
        assert!(matches!(recycle_bin(), Availability::Value(_)));
        let gone = std::env::temp_dir().join("fp-no-such-file-to-recycle.bin");
        assert_eq!(recycle(&gone), RecycleOutcome::Missing);
    }
}
