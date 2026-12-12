//! Read-only registry access: open a key, list its values, check that a key or value exists.
//! Hand-written declarations like `ffi.rs`. Keys are opened with `KEY_READ` only; nothing
//! here can write (H2).

use std::ptr;

use super::ffi::wide;

pub(crate) type Hkey = isize;

/// Predefined roots are sign-extended 32-bit values (`(HKEY)(ULONG_PTR)(LONG)0x8000000x`).
pub(crate) const HKEY_CURRENT_USER: Hkey = 0x8000_0001_u32 as i32 as isize;
pub(crate) const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002_u32 as i32 as isize;

const KEY_READ: u32 = 0x2_0019;
const ERROR_SUCCESS: u32 = 0;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_NO_MORE_ITEMS: u32 = 259;
/// `RRF_RT_ANY`: accept any value type.
const RRF_RT_ANY: u32 = 0x0000_ffff;
/// Longest value name the registry allows, plus the terminator.
const MAX_NAME: usize = 16_384;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: Hkey, sub_key: *const u16, options: u32, sam: u32, result: *mut Hkey) -> u32;
    fn RegEnumValueW(
        key: Hkey,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> u32;
    fn RegGetValueW(
        key: Hkey,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut u8,
        data_len: *mut u32,
    ) -> u32;
    fn RegCloseKey(key: Hkey) -> u32;
}

/// Why a registry read didn't produce an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegError {
    AccessDenied,
    Other(u32),
}

/// An open key, closed on drop.
struct Key(Hkey);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: closing a handle this wrapper opened and owns.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn map_err(code: u32) -> RegError {
    if code == ERROR_ACCESS_DENIED {
        RegError::AccessDenied
    } else {
        RegError::Other(code)
    }
}

/// `Ok(None)` when the key doesn't exist.
fn open(root: Hkey, path: &str) -> Result<Option<Key>, RegError> {
    let sub = wide(path);
    let mut key: Hkey = 0;
    // SAFETY: `sub` is NUL-terminated and outlives the call; `key` is a valid out pointer.
    match unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut key) } {
        ERROR_SUCCESS => Ok(Some(Key(key))),
        ERROR_FILE_NOT_FOUND => Ok(None),
        code => Err(map_err(code)),
    }
}

pub(crate) fn key_exists(root: Hkey, path: &str) -> Result<bool, RegError> {
    open(root, path).map(|k| k.is_some())
}

pub(crate) fn value_exists(root: Hkey, path: &str, name: &str) -> Result<bool, RegError> {
    let (sub, value) = (wide(path), wide(name));
    let mut len = 0u32;
    // SAFETY: strings are NUL-terminated; a null data pointer asks only for the size.
    let code = unsafe {
        RegGetValueW(root, sub.as_ptr(), value.as_ptr(), RRF_RT_ANY, ptr::null_mut(), ptr::null_mut(), &mut len)
    };
    match code {
        ERROR_SUCCESS | ERROR_MORE_DATA => Ok(true),
        ERROR_FILE_NOT_FOUND => Ok(false),
        code => Err(map_err(code)),
    }
}

/// Every value in a key: its name and up to the first 64 bytes of its data. A missing key
/// gives an empty list.
pub(crate) fn values(root: Hkey, path: &str) -> Result<Vec<(String, Vec<u8>)>, RegError> {
    let Some(key) = open(root, path)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut name = vec![0u16; MAX_NAME];
    for index in 0u32.. {
        let mut name_len = MAX_NAME as u32;
        let mut data = [0u8; 64];
        let mut data_len = data.len() as u32;
        // SAFETY: buffers and their lengths are valid for the call; the key is open.
        let code = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_len,
                ptr::null_mut(),
                ptr::null_mut(),
                data.as_mut_ptr(),
                &mut data_len,
            )
        };
        match code {
            ERROR_SUCCESS => {
                let n = String::from_utf16_lossy(&name[..name_len as usize]);
                let len = (data_len as usize).min(data.len());
                out.push((n, data[..len].to_vec()));
            }
            // Data longer than 64 bytes isn't needed: ask again for the name alone.
            ERROR_MORE_DATA => {
                let mut name_len = MAX_NAME as u32;
                // SAFETY: as above; null data pointers ask for the name only.
                let code = unsafe {
                    RegEnumValueW(
                        key.0,
                        index,
                        name.as_mut_ptr(),
                        &mut name_len,
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                        ptr::null_mut(),
                    )
                };
                if code != ERROR_SUCCESS {
                    return Err(map_err(code));
                }
                out.push((String::from_utf16_lossy(&name[..name_len as usize]), Vec::new()));
            }
            ERROR_NO_MORE_ITEMS => break,
            code => return Err(map_err(code)),
        }
    }
    Ok(out)
}

/// `RRF_RT_REG_SZ`: accept only string values.
const RRF_RT_REG_SZ: u32 = 0x0000_0002;

/// A string value, or `Ok(None)` if the key or value doesn't exist.
pub(crate) fn string_value(root: Hkey, path: &str, name: &str) -> Result<Option<String>, RegError> {
    let (sub, value) = (wide(path), wide(name));
    let mut buf = vec![0u16; 256];
    let mut len = u32::try_from(buf.len() * 2).unwrap_or(u32::MAX);
    // SAFETY: strings are NUL-terminated; `buf` holds `len` bytes and outlives the call.
    let code = unsafe {
        RegGetValueW(root, sub.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    match code {
        ERROR_SUCCESS => {
            let chars = (len as usize / 2).min(buf.len());
            Ok(Some(String::from_utf16_lossy(&buf[..chars]).trim_end_matches('\0').to_owned()))
        }
        ERROR_FILE_NOT_FOUND => Ok(None),
        code => Err(map_err(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_well_known_keys_without_writing() {
        // Present on every Windows install, readable by standard users.
        let path = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert_eq!(key_exists(HKEY_LOCAL_MACHINE, path), Ok(true));
        assert_eq!(value_exists(HKEY_LOCAL_MACHINE, path, "CurrentBuild"), Ok(true));
        assert_eq!(value_exists(HKEY_LOCAL_MACHINE, path, "NoSuchValue-FixPoint"), Ok(false));
        assert_eq!(key_exists(HKEY_CURRENT_USER, r"Software\NoSuchKey-FixPoint"), Ok(false));
        assert!(values(HKEY_LOCAL_MACHINE, path).unwrap().iter().any(|(n, _)| n == "CurrentBuild"));
        let build = string_value(HKEY_LOCAL_MACHINE, path, "CurrentBuild").unwrap().unwrap();
        assert!(build.parse::<u32>().is_ok(), "{build}");
        assert_eq!(string_value(HKEY_LOCAL_MACHINE, path, "NoSuchValue-FixPoint"), Ok(None));
    }
}
