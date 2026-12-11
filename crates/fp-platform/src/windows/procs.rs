//! Windows rules for the Running table: Foreground / Background / System, which processes
//! are never ended, and publisher + description from the file's version resource.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::Path;

use fp_model::{Availability, ProcessKind};

use super::ffi;
use crate::processes::{FileInfo, ProcessHooks, Raw};

/// Core OS processes, whatever session they run in.
const CORE: [&str; 15] = [
    "system", "registry", "secure system", "memory compression", "system idle process", "idle",
    "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe",
    "lsaiso.exe", "fontdrvhost.exe", "dwm.exe",
];

/// User-session parts of the Windows shell. Ending them closes the taskbar, Start or input.
const SHELL: [&str; 10] = [
    "explorer.exe", "sihost.exe", "applicationframehost.exe", "startmenuexperiencehost.exe",
    "shellexperiencehost.exe", "searchhost.exe", "textinputhost.exe", "lockapp.exe",
    "ctfmon.exe", "taskhostw.exe",
];

const FRAME_HOST: &str = "applicationframehost.exe";

pub(crate) struct WinHooks {
    /// Processes that own a visible app window this round.
    app_pids: HashSet<u32>,
    /// pid → session, keyed with the start time so a reused pid is looked up again.
    sessions: HashMap<(u32, u64), Option<u32>>,
    /// `c:\windows\`, lower-case.
    windows_dir: String,
}

impl WinHooks {
    pub(crate) fn new() -> Self {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        Self {
            app_pids: HashSet::new(),
            sessions: HashMap::new(),
            windows_dir: format!("{}\\", root.trim_end_matches('\\').to_lowercase()),
        }
    }

    fn session(&mut self, raw: &Raw) -> Option<u32> {
        *self.sessions.entry((raw.pid, raw.started)).or_insert_with(|| ffi::session_of(raw.pid))
    }
}

/// Pids owning a visible app window. Store apps draw inside ApplicationFrameHost's frame;
/// the app's own process owns a child window, so frames of that host are looked into.
pub(crate) fn app_window_pids(frame_hosts: &HashSet<u32>) -> HashSet<u32> {
    let mut pids = HashSet::new();
    for hwnd in ffi::top_level_windows() {
        if !ffi::is_app_window(hwnd) {
            continue;
        }
        let pid = ffi::window_pid(hwnd);
        pids.insert(pid);
        if frame_hosts.contains(&pid) {
            pids.extend(ffi::child_windows(hwnd).into_iter().map(ffi::window_pid).filter(|p| *p != pid));
        }
    }
    pids
}

impl ProcessHooks for WinHooks {
    fn begin(&mut self, raws: &[Raw]) {
        let frame_hosts: HashSet<u32> =
            raws.iter().filter(|r| r.name.eq_ignore_ascii_case(FRAME_HOST)).map(|r| r.pid).collect();
        self.app_pids = app_window_pids(&frame_hosts);
        // Forget sessions of processes that are gone.
        let alive: HashSet<(u32, u64)> = raws.iter().map(|r| (r.pid, r.started)).collect();
        self.sessions.retain(|k, _| alive.contains(k));
    }

    fn classify(&mut self, raw: &Raw) -> ProcessKind {
        let name = raw.name.to_lowercase();
        if raw.pid == 0 || raw.pid == 4 || CORE.contains(&name.as_str()) {
            return ProcessKind::System;
        }
        match self.session(raw) {
            // Session 0 holds services and other non-interactive OS processes.
            Some(0) | None => ProcessKind::System,
            Some(_) if self.app_pids.contains(&raw.pid) => ProcessKind::Foreground,
            Some(_) => ProcessKind::Background,
        }
    }

    fn protected(&self, raw: &Raw, kind: ProcessKind) -> Option<String> {
        let name = raw.name.to_lowercase();
        if SHELL.contains(&name.as_str()) {
            return Some("Part of the Windows shell; ending it closes the taskbar, Start or typing".into());
        }
        let in_windows = raw
            .exe
            .as_ref()
            .is_some_and(|p| p.to_string_lossy().to_lowercase().starts_with(&self.windows_dir));
        // Background programs from C:\Windows are Windows components; apps with windows
        // there (Notepad, Paint) can still be ended.
        (kind == ProcessKind::Background && in_windows).then(|| "Part of Windows".to_owned())
    }

    fn file_info(&mut self, exe: &Path) -> FileInfo {
        let (company, description) = version_strings(exe);
        FileInfo {
            publisher: company.map_or_else(
                || Availability::not_supported("The file doesn't name a publisher"),
                Availability::Value,
            ),
            description,
        }
    }

    fn system_reason(&self) -> &'static str {
        "Windows needs this process; ending it could crash or sign you out"
    }
}

#[link(name = "version")]
extern "system" {
    fn GetFileVersionInfoSizeW(file: *const u16, handle: *mut u32) -> u32;
    fn GetFileVersionInfoW(file: *const u16, handle: u32, len: u32, data: *mut c_void) -> i32;
    fn VerQueryValueW(block: *const c_void, sub_block: *const u16, buffer: *mut *mut c_void, len: *mut u32) -> i32;
}

/// `CompanyName` and `FileDescription` from an executable's version resource.
pub(crate) fn version_strings(path: &Path) -> (Option<String>, Option<String>) {
    let file = ffi::wide(path.as_os_str());
    let mut ignored = 0u32;
    // SAFETY: `file` is NUL-terminated; out pointer valid.
    let size = unsafe { GetFileVersionInfoSizeW(file.as_ptr(), &mut ignored) };
    if size == 0 {
        return (None, None);
    }
    // u16 storage keeps the block 2-byte aligned for the UTF-16 strings inside it.
    let mut block = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: `block` holds at least `size` bytes.
    if unsafe { GetFileVersionInfoW(file.as_ptr(), 0, size, block.as_mut_ptr().cast()) } == 0 {
        return (None, None);
    }
    let query = |sub: &str| -> Option<(*const c_void, u32)> {
        let sub = ffi::wide(sub);
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: `block` is a version block filled above; the result points into it.
        let ok = unsafe { VerQueryValueW(block.as_ptr().cast(), sub.as_ptr(), &mut ptr, &mut len) } != 0;
        (ok && !ptr.is_null() && len > 0).then_some((ptr.cast_const(), len))
    };
    let mut languages: Vec<String> = Vec::new();
    if let Some((ptr, len)) = query("\\VarFileInfo\\Translation") {
        for i in 0..(len as usize / 4) {
            // SAFETY: the translation table is `len` bytes of (language, code page) u16 pairs.
            let (lang, cp) = unsafe {
                let p = ptr.cast::<u16>().add(i * 2);
                (p.read_unaligned(), p.add(1).read_unaligned())
            };
            languages.push(format!("{lang:04x}{cp:04x}"));
        }
    }
    languages.extend(["040904b0", "040904e4", "04090000"].map(String::from));
    let text = |key: &str| -> Option<String> {
        languages.iter().find_map(|lang| {
            let (ptr, len) = query(&format!("\\StringFileInfo\\{lang}\\{key}"))?;
            // SAFETY: for string values `len` counts UTF-16 units inside `block`.
            let units = unsafe { std::slice::from_raw_parts(ptr.cast::<u16>(), len as usize) };
            let s = String::from_utf16_lossy(units);
            let s = s.trim_matches(char::from(0)).trim();
            (!s.is_empty()).then(|| s.to_owned())
        })
    };
    (text("CompanyName"), text("FileDescription"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_version_strings_of_a_windows_binary() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let (company, description) = version_strings(Path::new(&format!("{root}\\System32\\cmd.exe")));
        assert_eq!(company.as_deref(), Some("Microsoft Corporation"));
        assert!(description.is_some());
    }

    #[test]
    fn classifies_core_processes_as_system() {
        let mut hooks = WinHooks::new();
        let raw = Raw { pid: 1234, parent: None, name: "csrss.exe".into(), exe: None, cpu: 0.0, memory: 0, started: 1 };
        assert_eq!(hooks.classify(&raw), ProcessKind::System);
        let shell = Raw { name: "explorer.exe".into(), ..raw };
        assert!(hooks.protected(&shell, ProcessKind::Foreground).is_some());
    }
}
