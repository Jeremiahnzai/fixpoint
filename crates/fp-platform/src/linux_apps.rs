//! Linux support for the Apps page: process ownership rules, and screen time through X11.
//!
//! Wayland deliberately gives apps no way to see which window is in front, so tracking is
//! reported as unsupported there (spec §9). On X11 only two root/window properties are
//! read: the active window id and its process id. Never names or titles (H9).

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use fp_model::{Availability, LocalDate, ProcessKind, TrackingSupport};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use crate::processes::{FileInfo, ProcessHooks, Raw};
use crate::ForegroundProbe;

/// Parts of the user's desktop session; ending them can log out or break sound or input.
const SESSION: [&str; 12] = [
    "systemd", "dbus-daemon", "dbus-broker", "gnome-shell", "gnome-session-binary", "plasmashell",
    "kwin_x11", "kwin_wayland", "xorg", "xwayland", "pipewire", "wireplumber",
];
const SESSION_PREFIXES: [&str; 5] = ["gsd-", "xdg-", "gvfs", "at-spi", "pulseaudio"];

fn owner_of(path: &Path) -> Option<u32> {
    fs::metadata(path).ok().map(|m| m.uid())
}

pub(crate) struct LinuxHooks {
    my_uid: Option<u32>,
}

impl LinuxHooks {
    pub(crate) fn new() -> Self {
        Self { my_uid: owner_of(Path::new("/proc/self")) }
    }
}

impl ProcessHooks for LinuxHooks {
    fn classify(&mut self, raw: &Raw) -> ProcessKind {
        // pid 1 is init, pid 2 kthreadd; its children are kernel threads.
        if raw.pid <= 2 || raw.parent == Some(2) {
            return ProcessKind::System;
        }
        let owner = owner_of(&Path::new("/proc").join(raw.pid.to_string()));
        match (owner, self.my_uid) {
            (Some(owner), Some(me)) if owner == me => ProcessKind::User,
            _ => ProcessKind::System,
        }
    }

    fn protected(&self, raw: &Raw, _kind: ProcessKind) -> Option<String> {
        let name = raw.name.to_lowercase();
        let session = SESSION.contains(&name.as_str()) || SESSION_PREFIXES.iter().any(|p| name.starts_with(p));
        session.then(|| "Part of your desktop session; ending it can log you out or stop sound or input".to_owned())
    }

    fn file_info(&mut self, _exe: &Path) -> FileInfo {
        FileInfo {
            publisher: Availability::not_supported("Linux programs don't record a publisher"),
            description: None,
        }
    }

    fn system_reason(&self) -> &'static str {
        "Belongs to the system or another account"
    }
}

/// Why tracking can't work in this session, if it can't.
fn session_support() -> TrackingSupport {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"));
    if wayland {
        return TrackingSupport::Unsupported {
            reason: "Wayland doesn't let apps see which window is in front, so screen time can't be recorded in a Wayland session. It works in an X11 session.".into(),
        };
    }
    if std::env::var_os("DISPLAY").is_none() {
        return TrackingSupport::Unsupported { reason: "No graphical session was found".into() };
    }
    TrackingSupport::Supported
}

struct X11 {
    conn: RustConnection,
    root: u32,
    active_window: u32,
    window_pid: u32,
}

impl X11 {
    fn connect() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen)?.root;
        let active_window = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW").ok()?.reply().ok()?.atom;
        let window_pid = conn.intern_atom(false, b"_NET_WM_PID").ok()?.reply().ok()?.atom;
        Some(Self { conn, root, active_window, window_pid })
    }

    /// Process id of the active window. `Ok(None)` when nothing is active.
    fn active_pid(&self) -> Result<Option<u32>, Box<dyn std::error::Error>> {
        let reply = self
            .conn
            .get_property(false, self.root, self.active_window, AtomEnum::WINDOW, 0, 1)?
            .reply()?;
        let Some(window) = reply.value32().and_then(|mut v| v.next()).filter(|w| *w != 0) else {
            return Ok(None);
        };
        let reply = self
            .conn
            .get_property(false, window, self.window_pid, AtomEnum::CARDINAL, 0, 1)?
            .reply()?;
        Ok(reply.value32().and_then(|mut v| v.next()))
    }
}

pub(crate) struct X11Foreground {
    support: TrackingSupport,
    x11: Option<X11>,
}

impl X11Foreground {
    pub(crate) fn new() -> Self {
        Self { support: session_support(), x11: None }
    }
}

fn exe_name_of(pid: u32) -> Option<String> {
    fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .or_else(|| fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_owned()))
        .filter(|n| !n.is_empty())
}

impl ForegroundProbe for X11Foreground {
    fn support(&self) -> TrackingSupport {
        self.support.clone()
    }

    fn foreground_exe(&mut self) -> Option<String> {
        if self.support != TrackingSupport::Supported {
            return None;
        }
        if self.x11.is_none() {
            self.x11 = X11::connect();
        }
        match self.x11.as_ref()?.active_pid() {
            Ok(pid) => pid.and_then(exe_name_of),
            Err(_) => {
                self.x11 = None; // reconnect next time
                None
            }
        }
    }
}

/// Today's date in the user's time zone.
pub fn local_today() -> LocalDate {
    // SAFETY: `time(NULL)` has no preconditions; `tm` is a valid out buffer for localtime_r.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return crate::common::utc_today();
        }
        LocalDate::new(tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_threads_and_init_are_system() {
        let mut hooks = LinuxHooks::new();
        let raw = Raw { pid: 1, parent: None, name: "systemd".into(), exe: None, cpu: 0.0, memory: 0, started: 0 };
        assert_eq!(hooks.classify(&raw), ProcessKind::System);
        let own = Raw { pid: std::process::id(), parent: Some(1), name: "test".into(), ..raw };
        assert_eq!(hooks.classify(&own), ProcessKind::User);
        assert!(hooks.protected(&Raw { name: "gnome-shell".into(), ..own }, ProcessKind::User).is_some());
    }

    #[test]
    fn local_date_is_plausible() {
        let d = local_today();
        assert!(d.year >= 2024 && (1..=12).contains(&d.month));
    }

    /// CI has no display: tracking must say so instead of failing.
    #[test]
    fn reports_missing_display_honestly() {
        let mut probe = X11Foreground::new();
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            assert!(matches!(probe.support(), TrackingSupport::Unsupported { .. }));
            assert_eq!(probe.foreground_exe(), None);
        }
    }
}
