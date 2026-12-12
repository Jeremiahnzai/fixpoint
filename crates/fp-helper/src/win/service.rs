//! Start, or stop and start, one allowlisted service through the Service Control Manager.
//! The allowlist was checked when the request was parsed; the start type is never changed.

use std::time::{Duration, Instant};

use super::done;
use super::ffi::wide;
use crate::events;
use fp_model::helper::HelperEvent;

const SC_MANAGER_CONNECT: u32 = 0x0001;
const SERVICE_QUERY_STATUS: u32 = 0x0004;
const SERVICE_START: u32 = 0x0010;
const SERVICE_STOP: u32 = 0x0020;
const SERVICE_CONTROL_STOP: u32 = 1;
const STOPPED: u32 = 1;
const RUNNING: u32 = 4;
const ERROR_SERVICE_ALREADY_RUNNING: i32 = 1056;
const ERROR_SERVICE_DISABLED: i32 = 1058;
const ERROR_DEPENDENT_SERVICES_RUNNING: i32 = 1051;
const WAIT: Duration = Duration::from_secs(30);

/// `SERVICE_STATUS` (winsvc.h).
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct Status {
    service_type: u32,
    current_state: u32,
    controls_accepted: u32,
    win32_exit_code: u32,
    service_exit_code: u32,
    check_point: u32,
    wait_hint: u32,
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenSCManagerW(machine: *const u16, database: *const u16, access: u32) -> isize;
    fn OpenServiceW(scm: isize, name: *const u16, access: u32) -> isize;
    fn QueryServiceStatus(service: isize, status: *mut Status) -> i32;
    fn ControlService(service: isize, control: u32, status: *mut Status) -> i32;
    fn StartServiceW(service: isize, argc: u32, argv: *const *const u16) -> i32;
    fn CloseServiceHandle(handle: isize) -> i32;
}

struct Handle(isize);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: closing a handle this value owns, once.
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

fn state(svc: &Handle) -> Option<u32> {
    let mut st = Status::default();
    // SAFETY: a valid service handle and a status struct we own.
    (unsafe { QueryServiceStatus(svc.0, &mut st) } != 0).then_some(st.current_state)
}

fn wait_for(svc: &Handle, want: u32) -> bool {
    let start = Instant::now();
    while start.elapsed() < WAIT {
        if state(svc) == Some(want) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

pub fn restart(name: &str) -> HelperEvent {
    let w = wide(name);
    // SAFETY: null machine/database mean "this PC, active database"; handles are checked.
    let scm = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
    if scm == 0 {
        return done(false, format!("The Service Control Manager couldn't be opened: {}", last_error()), false);
    }
    let scm = Handle(scm);
    // SAFETY: as above; `w` is NUL-terminated.
    let svc = unsafe { OpenServiceW(scm.0, w.as_ptr(), SERVICE_QUERY_STATUS | SERVICE_START | SERVICE_STOP) };
    if svc == 0 {
        return done(false, format!("{name} couldn't be opened: {}", last_error()), false);
    }
    let svc = Handle(svc);
    if state(&svc) == Some(RUNNING) {
        events::progress(None, &format!("Stopping {name}"));
        let mut st = Status::default();
        // SAFETY: a valid handle opened with SERVICE_STOP.
        if unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut st) } == 0 {
            let err = last_error();
            let why = if err.raw_os_error() == Some(ERROR_DEPENDENT_SERVICES_RUNNING) {
                "other running services depend on it".to_owned()
            } else {
                err.to_string()
            };
            return done(false, format!("{name} is running but couldn't be restarted: {why}."), false);
        }
        if !wait_for(&svc, STOPPED) {
            return done(false, format!("{name} didn't stop within 30 seconds."), false);
        }
    }
    events::progress(None, &format!("Starting {name}"));
    // SAFETY: a valid handle opened with SERVICE_START; no arguments.
    if unsafe { StartServiceW(svc.0, 0, std::ptr::null()) } == 0 {
        let err = last_error();
        match err.raw_os_error() {
            Some(ERROR_SERVICE_ALREADY_RUNNING) => {}
            Some(ERROR_SERVICE_DISABLED) => {
                return done(false, format!("{name} is disabled, so it can't start. FixPoint doesn't change that setting."), false)
            }
            _ => return done(false, format!("{name} couldn't start: {err}"), false),
        }
    }
    if wait_for(&svc, RUNNING) {
        done(true, format!("{name} is running."), false)
    } else {
        done(false, format!("{name} didn't reach the running state within 30 seconds."), false)
    }
}
