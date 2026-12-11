//! Win32 declarations for windows, processes, version resources and icons.
//!
//! Hand-written like `pdh.rs`: a handful of stable C signatures. Nothing here reads window
//! text, titles or class names (H9); `tests/no_window_titles.rs` enforces that.

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;

pub(crate) type Hwnd = isize;
pub(crate) type Handle = isize;
type Bool = i32;
type EnumProc = unsafe extern "system" fn(Hwnd, isize) -> Bool;

pub(crate) const GW_OWNER: u32 = 4;
pub(crate) const GWL_EXSTYLE: i32 = -20;
pub(crate) const WS_EX_TOOLWINDOW: isize = 0x80;
pub(crate) const DWMWA_CLOAKED: u32 = 14;
pub(crate) const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

#[link(name = "user32")]
extern "system" {
    pub(crate) fn EnumWindows(callback: EnumProc, lparam: isize) -> Bool;
    pub(crate) fn EnumChildWindows(parent: Hwnd, callback: EnumProc, lparam: isize) -> Bool;
    pub(crate) fn IsWindowVisible(hwnd: Hwnd) -> Bool;
    pub(crate) fn GetWindow(hwnd: Hwnd, cmd: u32) -> Hwnd;
    pub(crate) fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    pub(crate) fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
    pub(crate) fn GetForegroundWindow() -> Hwnd;
}

#[link(name = "dwmapi")]
extern "system" {
    pub(crate) fn DwmGetWindowAttribute(hwnd: Hwnd, attr: u32, value: *mut c_void, size: u32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub(crate) fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> Bool;
    pub(crate) fn OpenProcess(access: u32, inherit: Bool, pid: u32) -> Handle;
    pub(crate) fn CloseHandle(handle: Handle) -> Bool;
    pub(crate) fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> Bool;
}

/// UTF-16, NUL-terminated, for `W` APIs.
pub(crate) fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Owner process of a window.
pub(crate) fn window_pid(hwnd: Hwnd) -> u32 {
    let mut pid = 0u32;
    // SAFETY: plain query on a window handle; `pid` is a valid out pointer.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

unsafe extern "system" fn push_hwnd(hwnd: Hwnd, lparam: isize) -> Bool {
    // SAFETY: `lparam` is the `&mut Vec<Hwnd>` passed by `top_level_windows` /
    // `child_windows`, alive for the duration of the (synchronous) enumeration.
    let list = unsafe { &mut *(lparam as *mut Vec<Hwnd>) };
    list.push(hwnd);
    1
}

pub(crate) fn top_level_windows() -> Vec<Hwnd> {
    let mut list: Vec<Hwnd> = Vec::new();
    // SAFETY: the callback only pushes into `list`, which outlives the call.
    unsafe { EnumWindows(push_hwnd, &mut list as *mut Vec<Hwnd> as isize) };
    list
}

pub(crate) fn child_windows(parent: Hwnd) -> Vec<Hwnd> {
    let mut list: Vec<Hwnd> = Vec::new();
    // SAFETY: as above.
    unsafe { EnumChildWindows(parent, push_hwnd, &mut list as *mut Vec<Hwnd> as isize) };
    list
}

/// A window the user would call an app window: visible, not owned by another window, not a
/// tool window, and not cloaked (suspended Store apps keep invisible "cloaked" frames).
pub(crate) fn is_app_window(hwnd: Hwnd) -> bool {
    // SAFETY: read-only queries on a window handle; stale handles just return 0.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || GetWindow(hwnd, GW_OWNER) != 0 {
            return false;
        }
        if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW != 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let hr = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        !(hr == 0 && cloaked != 0)
    }
}

/// Session of a process (0 = services and the OS). `None` if Windows won't say.
pub(crate) fn session_of(pid: u32) -> Option<u32> {
    let mut session = 0u32;
    // SAFETY: `session` is a valid out pointer.
    (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
}

/// Executable file name of a process (`chrome.exe`).
pub(crate) fn exe_name_of(pid: u32) -> Option<String> {
    // SAFETY: the handle is checked and always closed; the buffer length is passed in/out.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle == 0 {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(handle);
        if !ok {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_owned).filter(|n| !n.is_empty())
    }
}
