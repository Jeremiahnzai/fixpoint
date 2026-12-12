//! Small shared Win32 pieces.

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    pub fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
    pub fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
    pub fn FreeLibrary(module: isize) -> i32;
}

pub const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;

pub fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// `C:\Windows\System32` (asked from Windows, never from an environment variable).
pub fn system32() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    // SAFETY: the buffer and its length match; Windows writes at most that many characters.
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

/// A system DLL, loaded from System32 only and freed on drop.
pub struct Library(isize);

impl Library {
    pub fn system(name: &str) -> Option<Self> {
        let w = wide(name);
        // SAFETY: a NUL-terminated name; the search is limited to System32.
        let m = unsafe { LoadLibraryExW(w.as_ptr(), 0, LOAD_LIBRARY_SEARCH_SYSTEM32) };
        (m != 0).then_some(Self(m))
    }

    /// The export's address; the caller transmutes it to the documented signature.
    pub fn get(&self, name: &std::ffi::CStr) -> Option<*mut c_void> {
        // SAFETY: a valid module handle and a NUL-terminated export name.
        let f = unsafe { GetProcAddress(self.0, name.as_ptr().cast()) };
        (!f.is_null()).then_some(f)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: releasing the handle this value owns, once.
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
