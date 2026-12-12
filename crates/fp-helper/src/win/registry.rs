//! The few registry writes the helper makes: `StartupApproved` values and Disk Cleanup's
//! `StateFlags` selections. Keys are opened with only the rights each write needs.

use super::ffi::wide;

pub type Hkey = isize;
pub const HKEY_CURRENT_USER: Hkey = 0x8000_0001_u32 as i32 as isize;
pub const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002_u32 as i32 as isize;
const KEY_QUERY_VALUE: u32 = 0x0001;
const KEY_SET_VALUE: u32 = 0x0002;
const KEY_WOW64_64KEY: u32 = 0x0100;
const REG_BINARY: u32 = 3;
const REG_DWORD: u32 = 4;
const ERROR_SUCCESS: u32 = 0;
const ERROR_FILE_NOT_FOUND: u32 = 2;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: Hkey, sub: *const u16, options: u32, sam: u32, out: *mut Hkey) -> u32;
    fn RegCreateKeyExW(
        key: Hkey,
        sub: *const u16,
        reserved: u32,
        class: *const u16,
        options: u32,
        sam: u32,
        security: *const std::ffi::c_void,
        out: *mut Hkey,
        disposition: *mut u32,
    ) -> u32;
    fn RegQueryValueExW(key: Hkey, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> u32;
    fn RegSetValueExW(key: Hkey, name: *const u16, reserved: u32, kind: u32, data: *const u8, len: u32) -> u32;
    fn RegDeleteValueW(key: Hkey, name: *const u16) -> u32;
    fn RegCloseKey(key: Hkey) -> u32;
}

pub struct Key(Hkey);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: closing a key this value owns, once.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn err(code: u32) -> String {
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

fn open_with(root: Hkey, path: &str, sam: u32) -> Result<Option<Key>, String> {
    let p = wide(path);
    let mut k: Hkey = 0;
    // SAFETY: NUL-terminated path; the handle is owned by `Key`.
    match unsafe { RegOpenKeyExW(root, p.as_ptr(), 0, sam | KEY_WOW64_64KEY, &mut k) } {
        ERROR_SUCCESS => Ok(Some(Key(k))),
        ERROR_FILE_NOT_FOUND => Ok(None),
        code => Err(err(code)),
    }
}

/// Opens a key for setting values, or `None` if it doesn't exist.
pub fn open_for_write(root: Hkey, path: &str) -> Result<Option<Key>, String> {
    open_with(root, path, KEY_SET_VALUE | KEY_QUERY_VALUE)
}

/// Opens (creating if needed) a key for setting values.
pub fn create(root: Hkey, path: &str) -> Result<Key, String> {
    let p = wide(path);
    let (mut k, mut disposition): (Hkey, u32) = (0, 0);
    // SAFETY: NUL-terminated path, default security; the handle is owned by `Key`.
    let code = unsafe {
        RegCreateKeyExW(
            root,
            p.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_SET_VALUE | KEY_QUERY_VALUE | KEY_WOW64_64KEY,
            std::ptr::null(),
            &mut k,
            &mut disposition,
        )
    };
    if code == ERROR_SUCCESS {
        Ok(Key(k))
    } else {
        Err(err(code))
    }
}

/// Whether `name` exists under `path`.
pub fn value_exists(root: Hkey, path: &str, name: &str) -> Result<bool, String> {
    let Some(key) = open_with(root, path, KEY_QUERY_VALUE)? else { return Ok(false) };
    let n = wide(name);
    // SAFETY: a valid key and NUL-terminated name; no data buffer is passed.
    let code = unsafe {
        RegQueryValueExW(key.0, n.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    match code {
        ERROR_SUCCESS => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        c => Err(err(c)),
    }
}

impl Key {
    fn set(&self, name: &str, kind: u32, data: &[u8]) -> Result<(), String> {
        let n = wide(name);
        // SAFETY: a key opened with KEY_SET_VALUE; the data pointer and length match.
        match unsafe { RegSetValueExW(self.0, n.as_ptr(), 0, kind, data.as_ptr(), data.len() as u32) } {
            ERROR_SUCCESS => Ok(()),
            code => Err(err(code)),
        }
    }

    pub fn set_binary(&self, name: &str, data: &[u8]) -> Result<(), String> {
        self.set(name, REG_BINARY, data)
    }

    pub fn set_dword(&self, name: &str, v: u32) -> Result<(), String> {
        self.set(name, REG_DWORD, &v.to_le_bytes())
    }

    pub fn delete(&self, name: &str) {
        let n = wide(name);
        // SAFETY: a key opened with KEY_SET_VALUE and a NUL-terminated name.
        unsafe {
            RegDeleteValueW(self.0, n.as_ptr());
        }
    }
}
