//! The few registry writes the helper makes (`StartupApproved` values and Disk Cleanup's
//! `StateFlags` selections) and the reads it does itself instead of trusting the app: an
//! Uninstall entry's values. Keys are opened with only the rights each call needs.

use super::ffi::wide;

pub type Hkey = isize;
pub const HKEY_CURRENT_USER: Hkey = 0x8000_0001_u32 as i32 as isize;
pub const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002_u32 as i32 as isize;
const KEY_QUERY_VALUE: u32 = 0x0001;
const KEY_SET_VALUE: u32 = 0x0002;
const KEY_ENUMERATE_SUB_KEYS: u32 = 0x0008;
const KEY_WOW64_64KEY: u32 = 0x0100;
const KEY_WOW64_32KEY: u32 = 0x0200;
/// `RRF_RT_REG_SZ` (`REG_EXPAND_SZ` values are expanded first) and `RRF_RT_REG_DWORD`.
const RRF_RT_REG_SZ: u32 = 0x0000_0002;
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_NO_MORE_ITEMS: u32 = 259;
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
    fn RegGetValueW(key: Hkey, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> u32;
    fn RegEnumKeyExW(
        key: Hkey,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        class: *mut u16,
        class_len: *mut u32,
        written: *mut i64,
    ) -> u32;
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
    open_in_view(root, path, sam | KEY_WOW64_64KEY)
}

fn open_in_view(root: Hkey, path: &str, sam: u32) -> Result<Option<Key>, String> {
    let p = wide(path);
    let mut k: Hkey = 0;
    // SAFETY: NUL-terminated path; the handle is owned by `Key`.
    match unsafe { RegOpenKeyExW(root, p.as_ptr(), 0, sam, &mut k) } {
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

fn view(wow64: bool) -> u32 {
    if wow64 {
        KEY_WOW64_32KEY
    } else {
        KEY_WOW64_64KEY
    }
}

/// Opens a key for reading values, in the 32-bit registry view when `wow64`.
pub fn open_read(root: Hkey, path: &str, wow64: bool) -> Result<Option<Key>, String> {
    open_in_view(root, path, KEY_QUERY_VALUE | view(wow64))
}

/// The names of a key's subkeys; a missing key gives an empty list.
pub fn subkeys(root: Hkey, path: &str, wow64: bool) -> Result<Vec<String>, String> {
    let Some(key) = open_in_view(root, path, KEY_ENUMERATE_SUB_KEYS | view(wow64))? else { return Ok(Vec::new()) };
    let (mut out, mut name) = (Vec::new(), vec![0u16; 256]);
    for index in 0u32.. {
        let mut len = name.len() as u32;
        // SAFETY: the key is open; `name` holds `len` characters; the other outputs are unused.
        let code = unsafe {
            RegEnumKeyExW(key.0, index, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
        };
        match code {
            ERROR_SUCCESS => out.push(String::from_utf16_lossy(&name[..len as usize])),
            ERROR_NO_MORE_ITEMS => break,
            ERROR_MORE_DATA => continue,
            c => return Err(err(c)),
        }
    }
    Ok(out)
}

impl Key {
    /// A string value, trimmed; `None` when missing, empty or not a string.
    pub fn string(&self, name: &str) -> Option<String> {
        let n = wide(name);
        let mut buf = vec![0u16; 512];
        for _ in 0..3 {
            let mut len = u32::try_from(buf.len() * 2).unwrap_or(u32::MAX);
            // SAFETY: an open key, a NUL-terminated name, and `buf` holds `len` bytes.
            let code = unsafe {
                RegGetValueW(self.0, std::ptr::null(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
            };
            match code {
                ERROR_SUCCESS => {
                    let chars = (len as usize / 2).min(buf.len());
                    let s = String::from_utf16_lossy(&buf[..chars]).trim_end_matches('\0').trim().to_owned();
                    return (!s.is_empty()).then_some(s);
                }
                ERROR_MORE_DATA => buf = vec![0u16; (len as usize / 2 + 2).max(buf.len() * 2).min(32_768)],
                _ => return None,
            }
        }
        None
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let n = wide(name);
        let (mut data, mut len) = (0u32, 4u32);
        // SAFETY: an open key; `data` is a 4-byte buffer and `len` says so.
        let code = unsafe {
            RegGetValueW(self.0, std::ptr::null(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut data as *mut u32).cast(), &mut len)
        };
        (code == ERROR_SUCCESS).then_some(data)
    }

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
