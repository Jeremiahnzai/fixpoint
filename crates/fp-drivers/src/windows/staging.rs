//! Protected staging folders for downloaded driver packages (helper only). A folder is
//! created with an ACL that lets only SYSTEM and Administrators in, so nothing running as
//! the user can swap files between the checks and the install. Before installing, the
//! helper checks the folder again: owner, a protected ACL with no other entries, and no
//! reparse point.

use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use fp_model::helper::STAGING_PREFIX;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
};
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT};

use super::wide;

/// Owner Administrators; protected DACL: full control for SYSTEM and Administrators only.
const SDDL: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";
/// Staging folders older than this are removed whenever the helper runs.
const MAX_AGE: Duration = Duration::from_secs(24 * 3600);

/// `%windir%\Temp`, which only administrators can list.
fn root() -> PathBuf {
    let windir = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    windir.join("Temp")
}

fn random_name() -> String {
    let a = RandomState::new().hash_one((std::process::id(), SystemTime::now()));
    let b = RandomState::new().hash_one(a);
    format!("{STAGING_PREFIX}{:016x}", a ^ b.rotate_left(29))
}

/// Creates a new protected folder; fails rather than reuse anything that already exists.
pub fn create() -> Result<(String, PathBuf), String> {
    let sddl = wide(SDDL);
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `sddl` is NUL-terminated; `sd` receives a LocalAlloc'd descriptor freed below.
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut sd, None) }
        .map_err(|e| format!("The folder's permissions couldn't be prepared: {e}"))?;
    let attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: false.into(),
    };
    let name = random_name();
    let path = root().join(&name);
    let p = wide(&path);
    // SAFETY: `p` is NUL-terminated; `attrs` points at the descriptor, freed after the call.
    let made = unsafe { CreateDirectoryW(PCWSTR(p.as_ptr()), Some(std::ptr::from_ref(&attrs))) };
    // SAFETY: frees the descriptor allocated above.
    let _ = unsafe { LocalFree(Some(HLOCAL(sd.0))) };
    made.map_err(|e| format!("The staging folder couldn't be created: {e}"))?;
    Ok((name, path))
}

/// The owner and DACL of `path` in SDDL form.
fn security_string(path: &Path) -> Result<String, String> {
    let p = wide(path);
    let mut sd = PSECURITY_DESCRIPTOR::default();
    let info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    // SAFETY: `p` is NUL-terminated; `sd` receives a LocalAlloc'd descriptor freed below.
    let err = unsafe { GetNamedSecurityInfoW(PCWSTR(p.as_ptr()), SE_FILE_OBJECT, info, None, None, None, None, &mut sd) };
    if err != ERROR_SUCCESS {
        return Err(format!("The staging folder's permissions couldn't be read (error {})", err.0));
    }
    let mut text = PWSTR::null();
    // SAFETY: `sd` came from the call above; `text` receives a LocalAlloc'd string.
    let converted = unsafe { ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, info, &mut text, None) };
    // SAFETY: `text` is NUL-terminated when the conversion succeeded.
    let out = converted.ok().and_then(|_| unsafe { text.to_string().ok() });
    // SAFETY: both were allocated by the calls above (null is allowed).
    unsafe {
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        let _ = LocalFree(Some(HLOCAL(sd.0)));
    }
    out.ok_or_else(|| "The staging folder's permissions couldn't be read".into())
}

/// The SID of every access-control entry: the last field of each `(…)` group.
fn ace_sids(dacl: &str) -> Vec<&str> {
    dacl.split('(').skip(1).filter_map(|ace| ace.split(')').next()?.rsplit(';').next()).collect()
}

/// Whether an SDDL string describes a folder only SYSTEM and Administrators control.
pub fn is_locked_down(sddl: &str) -> bool {
    let Some(rest) = sddl.strip_prefix("O:") else { return false };
    let Some((owner, dacl)) = rest.split_once("D:") else { return false };
    let flags = dacl.split('(').next().unwrap_or_default();
    let sids = ace_sids(dacl);
    matches!(owner, "BA" | "SY") && flags.contains('P') && !sids.is_empty() && sids.iter().all(|s| matches!(*s, "BA" | "SY"))
}

/// Opens a staging folder made by [`create`], after checking it's still locked down.
pub fn open(name: &str) -> Result<PathBuf, String> {
    let path = root().join(name);
    let meta = fs::symlink_metadata(&path).map_err(|_| "The downloaded package is gone. Download and check it again.".to_owned())?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err("The staging folder isn't a plain folder, so it isn't trusted".into());
    }
    if !is_locked_down(&security_string(&path)?) {
        return Err("The staging folder's permissions were changed, so its contents aren't trusted".into());
    }
    Ok(path)
}

pub fn remove(name: &str) {
    if let Ok(path) = open(name) {
        let _ = fs::remove_dir_all(path);
    }
}

/// Removes FixPoint staging folders older than a day.
pub fn prune() {
    let Ok(entries) = fs::read_dir(root()) else { return };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).unwrap_or_default() > MAX_AGE);
        if name.starts_with(STAGING_PREFIX) && old {
            remove(&name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_system_and_administrators_pass() {
        assert!(is_locked_down("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"));
        assert!(is_locked_down("O:SYD:PAI(A;OICIID;FA;;;SY)(A;OICI;FA;;;BA)"));
        assert!(!is_locked_down("O:BAD:(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"), "not protected");
        assert!(!is_locked_down("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BU)"), "users have access");
        assert!(!is_locked_down("O:S-1-5-21-1-2-3-1001D:P(A;OICI;FA;;;SY)"), "owned by a user");
        assert!(!is_locked_down("O:BAD:P"), "an empty DACL is suspicious");
    }

    #[test]
    fn names_are_well_formed_and_differ() {
        let (a, b) = (random_name(), random_name());
        assert_ne!(a, b);
        let install = fp_model::helper::HelperRequest::InstallDriver { staging: a.clone(), instance: r"PCI\X\1".into(), inf: "a.inf".into(), version: "1.0".into() };
        assert!(install.validate().is_ok(), "the helper accepts the names it makes");
        assert_eq!(a.len(), STAGING_PREFIX.len() + 16);
    }
}
