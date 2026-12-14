//! `recycle-leftovers`: moves folders an uninstalled app left in Program Files or ProgramData
//! to the Recycle Bin, after the user ticked each one. Every folder is checked again here:
//! inside one of those places (never the place itself or a shared folder), a real folder
//! (not a link), and not the install folder of an app that is still installed. Nothing is
//! deleted permanently unless Windows asks first (too big for the Recycle Bin).

use std::ffi::c_void;
use std::path::Path;

use fp_model::helper::HelperEvent;
use fp_model::uninstall::path_within;

use super::ffi::wide;
use super::known::Places;
use super::registry::{self, HKEY_LOCAL_MACHINE};
use super::done;
use crate::events;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const FO_DELETE: u32 = 3;
const FOF_SILENT: u16 = 0x0004;
const FOF_NOCONFIRMATION: u16 = 0x0010;
const FOF_ALLOWUNDO: u16 = 0x0040;
const FOF_NOERRORUI: u16 = 0x0400;
const FOF_WANTNUKEWARNING: u16 = 0x4000;
/// Folder names shared by many apps.
const SHARED: [&str; 9] =
    ["microsoft", "windows", "common files", "windowsapps", "package cache", "packages", "windows defender", "windows nt", "microsoft.net"];

/// `SHFILEOPSTRUCTW`; shellapi.h packs it to 1 byte on 32-bit Windows only.
#[allow(dead_code)] // filled in for Windows, not read back here except `aborted`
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

#[link(name = "shell32")]
extern "system" {
    fn SHFileOperationW(op: *mut FileOp) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
}

const COINIT_APARTMENTTHREADED: u32 = 0x2;

/// Install folders of apps still registered for all users.
fn still_installed(places: &Places) -> Vec<String> {
    let mut out = Vec::new();
    for wow64 in [false, true] {
        for key in registry::subkeys(HKEY_LOCAL_MACHINE, UNINSTALL, wow64).unwrap_or_default() {
            let Ok(Some(e)) = registry::open_read(HKEY_LOCAL_MACHINE, &format!(r"{UNINSTALL}\{key}"), wow64) else { continue };
            out.extend(e.string("InstallLocation").and_then(|l| places.usable_location(&l)));
        }
    }
    out
}

fn check(path: &str, places: &Places, installed: &[String]) -> Result<(), String> {
    let roots: Vec<&str> = places.program_files.iter().map(String::as_str).chain(places.program_data.as_deref()).collect();
    let inside = roots.iter().any(|r| path_within(path, r) && !path_within(r, path));
    if !inside || path_within(path, &places.windows) {
        return Err("it isn't inside Program Files or ProgramData".into());
    }
    let p = Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if SHARED.contains(&name.as_str()) || places.package_cache.as_deref().is_some_and(|c| path_within(path, c)) {
        return Err("it's a folder many apps share".into());
    }
    let meta = std::fs::symlink_metadata(p).map_err(|_| "it's no longer there".to_owned())?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err("it isn't a plain folder".into());
    }
    if installed.iter().any(|i| path_within(i, path) || path_within(path, i)) {
        return Err("an installed app still uses it".into());
    }
    Ok(())
}

fn recycle(path: &str) -> Result<(), String> {
    let mut from = wide(path);
    from.push(0); // a list of paths ends with an extra NUL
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
    // SAFETY: `op` and the double-NUL-terminated `from` outlive this synchronous call.
    let code = unsafe { SHFileOperationW(&mut op) };
    let aborted = op.aborted;
    match (code, aborted) {
        (_, a) if a != 0 => Err("Windows asked to delete it permanently and the answer was no".into()),
        (0, _) if !Path::new(path).exists() => Ok(()),
        (0, _) => Err("it's still there; a program may have files in it open".into()),
        (c, _) => Err(format!("Windows couldn't move it (error 0x{c:X})")),
    }
}

pub fn run(paths: &[String]) -> HelperEvent {
    // The shell's file operations want COM on this thread; the process exits right after.
    // SAFETY: plain COM initialisation for this short-lived thread.
    unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    let places = Places::read();
    let installed = still_installed(&places);
    let mut failed = 0;
    for path in paths {
        let result = check(path, &places, &installed).and_then(|()| recycle(path));
        match result {
            Ok(()) => events::line(&format!("Moved to the Recycle Bin: {path}")),
            Err(why) => {
                failed += 1;
                events::line(&format!("Left alone: {path} ({why})"));
            }
        }
    }
    match failed {
        0 => done(true, "The folders are in the Recycle Bin.", false),
        n => done(false, format!("{n} of {} folders were left alone.", paths.len()), false),
    }
}
