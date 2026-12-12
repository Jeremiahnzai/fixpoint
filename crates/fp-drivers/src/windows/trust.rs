//! Authenticode checks with `WinVerifyTrust` (§6.6): the package's catalog must carry a
//! valid signature, its signer is read from the certificate chain, and every file's hash
//! must be listed in that catalog. Nothing is trusted because of where it came from.

use std::ffi::c_void;
use std::fs::File;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::core::{w, GUID, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::Catalog::{
    CryptCATAdminAcquireContext2, CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminReleaseContext,
};
use windows::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2,
    WINTRUST_CATALOG_INFO, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL,
    WTD_CHOICE_CATALOG, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

use super::wide;
use crate::gate::Signature;

/// Runs one verification and always releases its state. `signer` reads the signer's name
/// while the state is still open.
///
/// # Safety
/// `data` must be fully initialised for the union choice it names, and everything it
/// points to must outlive the call.
unsafe fn verify(data: &mut WINTRUST_DATA, want_signer: bool) -> (i32, Option<String>) {
    let mut action: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    // SAFETY: the caller guarantees `data`; no window is used (UI none).
    let status = unsafe { WinVerifyTrust(HWND::default(), &mut action, (data as *mut WINTRUST_DATA).cast::<c_void>()) };
    let signer = if status == 0 && want_signer {
        // SAFETY: the state handle comes from the successful call above.
        unsafe { signer_name(data.hWVTStateData) }
    } else {
        None
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: closing the state opened above.
    unsafe { WinVerifyTrust(HWND::default(), &mut action, (data as *mut WINTRUST_DATA).cast::<c_void>()) };
    (status, signer)
}

/// The leaf certificate's display name.
///
/// # Safety
/// `state` must be a live `WinVerifyTrust` state handle.
unsafe fn signer_name(state: HANDLE) -> Option<String> {
    // SAFETY: the handle is live (caller); every pointer is checked before use.
    unsafe {
        let prov = WTHelperProvDataFromStateData(state);
        if prov.is_null() {
            return None;
        }
        let sgnr = WTHelperGetProvSignerFromChain(prov, 0, false, 0);
        if sgnr.is_null() || (*sgnr).csCertChain == 0 || (*sgnr).pasCertChain.is_null() {
            return None;
        }
        let cert = (*(*sgnr).pasCertChain).pCert;
        if cert.is_null() {
            return None;
        }
        let n = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, None) as usize;
        if n <= 1 {
            return None;
        }
        let mut buf = vec![0u16; n];
        let written = CertGetNameStringW(cert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut buf)) as usize;
        Some(String::from_utf16_lossy(&buf[..written.saturating_sub(1)]))
    }
}

fn describe(status: i32) -> String {
    let text = match status as u32 {
        0x800B_0100 => "the file isn't signed",
        0x8009_6010 => "the signature doesn't match the file (it was changed after signing)",
        0x800B_0109 => "the certificate chain doesn't end in a trusted root",
        0x800B_0101 => "the certificate has expired",
        0x800B_010C => "the certificate was revoked",
        0x800B_010E => "the certificate's revocation status couldn't be checked",
        0x800B_0111 => "the publisher is explicitly distrusted",
        _ => "Windows didn't accept the signature",
    };
    format!("{text} (0x{:08X})", status as u32)
}

/// Checks the catalog's own signature (revocation included) and reads its signer.
pub fn catalog_signature(catalog: &Path) -> Signature {
    let path = wide(catalog);
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(path.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        ..Default::default()
    };
    // SAFETY: `data` points at `file`, which points at `path`; all outlive the call.
    match unsafe { verify(&mut data, true) } {
        (0, Some(signer)) => Signature::Valid { signer },
        (0, None) => Signature::Invalid("the signer's name couldn't be read".into()),
        (status, _) => Signature::Invalid(describe(status)),
    }
}

/// A catalog-admin context for one hash algorithm (`None` = SHA-1).
struct CatAdmin(isize);

impl CatAdmin {
    fn open(sha256: bool) -> Option<Self> {
        let mut h = 0isize;
        let alg = if sha256 { w!("SHA256") } else { PCWSTR::null() };
        // SAFETY: `h` is a valid out-parameter; the algorithm name is a static string.
        unsafe { CryptCATAdminAcquireContext2(&mut h, None, alg, None, None) }.ok()?;
        Some(Self(h))
    }

    fn hash(&self, file: &Path) -> Option<Vec<u8>> {
        let f = File::open(file).ok()?;
        let handle = HANDLE(f.as_raw_handle());
        let mut len = 0u32;
        // SAFETY: a size query; `handle` stays open while `f` lives.
        let _ = unsafe { CryptCATAdminCalcHashFromFileHandle2(self.0, handle, &mut len, None, None) };
        if len == 0 || len > 64 {
            return None;
        }
        let mut hash = vec![0u8; len as usize];
        // SAFETY: `hash` holds `len` bytes.
        unsafe { CryptCATAdminCalcHashFromFileHandle2(self.0, handle, &mut len, Some(hash.as_mut_ptr()), None) }.ok()?;
        hash.truncate(len as usize);
        Some(hash)
    }

    /// Is `file`'s hash a member of `catalog`, and is the catalog validly signed?
    fn covers(&self, catalog: &[u16], file: &Path) -> bool {
        let Some(mut hash) = self.hash(file) else { return false };
        let tag: String = hash.iter().map(|b| format!("{b:02X}")).collect();
        let (tag, member) = (wide(&tag), wide(file));
        let Ok(f) = File::open(file) else { return false };
        let mut info = WINTRUST_CATALOG_INFO {
            cbStruct: size_of::<WINTRUST_CATALOG_INFO>() as u32,
            pcwszCatalogFilePath: PCWSTR(catalog.as_ptr()),
            pcwszMemberTag: PCWSTR(tag.as_ptr()),
            pcwszMemberFilePath: PCWSTR(member.as_ptr()),
            hMemberFile: HANDLE(f.as_raw_handle()),
            pbCalculatedFileHash: hash.as_mut_ptr(),
            cbCalculatedFileHash: hash.len() as u32,
            hCatAdmin: self.0,
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            // The catalog's revocation was checked once in `catalog_signature`.
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_CATALOG,
            Anonymous: WINTRUST_DATA_0 { pCatalog: &mut info },
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
            ..Default::default()
        };
        // SAFETY: every pointer in `info` refers to locals that outlive the call.
        unsafe { verify(&mut data, false) }.0 == 0
    }
}

impl Drop for CatAdmin {
    fn drop(&mut self) {
        // SAFETY: releases the context acquired in `open`.
        unsafe {
            let _ = CryptCATAdminReleaseContext(self.0, 0);
        }
    }
}

/// The names of the files whose hash isn't in `catalog` (SHA-256 entries first, then
/// SHA-1 for older catalogs). An empty list means every file matched.
pub fn uncovered(catalog: &Path, files: &[std::path::PathBuf]) -> Vec<String> {
    let cat = wide(catalog);
    let admins: Vec<CatAdmin> = [true, false].into_iter().filter_map(CatAdmin::open).collect();
    files
        .iter()
        .filter(|f| !admins.iter().any(|a| a.covers(&cat, f)))
        .map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
        .collect()
}
