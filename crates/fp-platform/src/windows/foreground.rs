//! Which executable is in front, for opt-in screen time (H9).
//!
//! Only the owning process of the foreground window is asked for; its title, class and
//! contents are never read.

use fp_model::{LocalDate, TrackingSupport};

use super::ffi;
use crate::ForegroundProbe;

/// Not counted as app use: the lock screen.
const NOT_APPS: [&str; 1] = ["lockapp.exe"];

#[derive(Default)]
pub(crate) struct WinForeground {
    /// Last (pid, exe name), so the name is looked up once per app switch.
    last: Option<(u32, String)>,
}

impl ForegroundProbe for WinForeground {
    fn support(&self) -> TrackingSupport {
        TrackingSupport::Supported
    }

    fn foreground_exe(&mut self) -> Option<String> {
        // SAFETY: no arguments; returns 0 when nothing is in front (e.g. while locked).
        let hwnd = unsafe { ffi::GetForegroundWindow() };
        if hwnd == 0 {
            return None;
        }
        let pid = ffi::window_pid(hwnd);
        if pid == 0 {
            return None;
        }
        if let Some((last_pid, name)) = &self.last {
            if *last_pid == pid {
                return Some(name.clone());
            }
        }
        let mut name = ffi::exe_name_of(pid)?;
        // Store apps: the frame belongs to ApplicationFrameHost; the app owns a child window.
        if name.eq_ignore_ascii_case("applicationframehost.exe") {
            if let Some(inner) = ffi::child_windows(hwnd)
                .into_iter()
                .map(ffi::window_pid)
                .find(|p| *p != pid && *p != 0)
                .and_then(ffi::exe_name_of)
            {
                name = inner;
            }
        }
        if NOT_APPS.iter().any(|n| name.eq_ignore_ascii_case(n)) {
            return None;
        }
        self.last = Some((pid, name.clone()));
        Some(name)
    }
}

// Filled in by Windows; only the date fields are read.
#[allow(dead_code)]
#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(time: *mut SystemTime);
}

/// Today's date in the user's time zone.
pub fn local_today() -> LocalDate {
    let mut t = SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, milliseconds: 0 };
    // SAFETY: `t` is a valid SYSTEMTIME out buffer.
    unsafe { GetLocalTime(&mut t) };
    LocalDate::new(i32::from(t.year), u32::from(t.month), u32::from(t.day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_date_is_plausible() {
        let d = local_today();
        assert!(d.year >= 2024 && (1..=12).contains(&d.month) && (1..=31).contains(&d.day));
    }

    /// CI runners have a desktop session or not; either way this must not panic.
    #[test]
    fn foreground_probe_does_not_panic() {
        let mut probe = WinForeground::default();
        let _ = probe.foreground_exe();
        assert_eq!(probe.support(), TrackingSupport::Supported);
    }
}
