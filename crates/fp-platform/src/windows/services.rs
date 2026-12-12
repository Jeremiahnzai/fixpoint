//! Service state and start type, read-only: the service manager is opened with
//! `SC_MANAGER_CONNECT` and services with query rights only (H2).

use std::ptr;

use fp_model::Availability;

use super::ffi::wide;
use crate::devices::{RunState, ServiceStatus, StartType};

const SC_MANAGER_CONNECT: u32 = 0x0001;
const SERVICE_QUERY_CONFIG: u32 = 0x0001;
const SERVICE_QUERY_STATUS: u32 = 0x0004;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_SERVICE_DOES_NOT_EXIST: u32 = 1060;
const SERVICE_STOPPED: u32 = 1;
const SERVICE_RUNNING: u32 = 4;
const SERVICE_AUTO_START: u32 = 2;
const SERVICE_DEMAND_START: u32 = 3;
const SERVICE_DISABLED: u32 = 4;

// Layout of SERVICE_STATUS; only some fields are read.
#[allow(dead_code)]
#[repr(C)]
#[derive(Default)]
struct RawStatus {
    service_type: u32,
    current_state: u32,
    controls_accepted: u32,
    exit_code: u32,
    service_exit_code: u32,
    check_point: u32,
    wait_hint: u32,
}

/// The fixed head of `QUERY_SERVICE_CONFIGW`; the strings follow in the same buffer.
#[allow(dead_code)]
#[repr(C)]
struct ConfigHead {
    service_type: u32,
    start_type: u32,
}

type ScHandle = isize;

#[link(name = "advapi32")]
extern "system" {
    fn OpenSCManagerW(machine: *const u16, database: *const u16, access: u32) -> ScHandle;
    fn OpenServiceW(manager: ScHandle, name: *const u16, access: u32) -> ScHandle;
    fn QueryServiceStatus(service: ScHandle, status: *mut RawStatus) -> i32;
    fn QueryServiceConfigW(service: ScHandle, config: *mut u8, size: u32, needed: *mut u32) -> i32;
    fn CloseServiceHandle(handle: ScHandle) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

struct Sc(ScHandle);

impl Drop for Sc {
    fn drop(&mut self) {
        // SAFETY: closing a handle this wrapper opened and owns.
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

fn last_error() -> u32 {
    // SAFETY: reads this thread's last-error value; no preconditions.
    unsafe { GetLastError() }
}

fn start_type(service: &Sc) -> StartType {
    let mut needed = 0u32;
    // SAFETY: a null buffer of size 0 asks only for the size.
    let ok = unsafe { QueryServiceConfigW(service.0, ptr::null_mut(), 0, &mut needed) };
    if ok == 0 && last_error() != ERROR_INSUFFICIENT_BUFFER {
        return StartType::Other;
    }
    // u64 elements keep the buffer aligned for the struct's pointer fields.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8).max(1)];
    let size = u32::try_from(buf.len() * 8).unwrap_or(u32::MAX);
    // SAFETY: `buf` is at least `needed` bytes, 8-byte aligned, and outlives the call.
    if unsafe { QueryServiceConfigW(service.0, buf.as_mut_ptr().cast(), size, &mut needed) } == 0 {
        return StartType::Other;
    }
    // SAFETY: the call succeeded, so the buffer starts with a QUERY_SERVICE_CONFIGW.
    let head = unsafe { &*buf.as_ptr().cast::<ConfigHead>() };
    match head.start_type {
        SERVICE_AUTO_START => StartType::Automatic,
        SERVICE_DEMAND_START => StartType::OnDemand,
        SERVICE_DISABLED => StartType::Disabled,
        _ => StartType::Other,
    }
}

/// `Value(None)` when the service isn't installed.
pub(crate) fn status(name: &str) -> Availability<Option<ServiceStatus>> {
    // SAFETY: null machine and database mean the local, active database.
    let manager = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT) };
    if manager == 0 {
        return Availability::Error(format!("The service list couldn't be opened (error {})", last_error()));
    }
    let manager = Sc(manager);
    let wide_name = wide(name);
    // SAFETY: `wide_name` is NUL-terminated and outlives the call.
    let service = unsafe { OpenServiceW(manager.0, wide_name.as_ptr(), SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG) };
    if service == 0 {
        return match last_error() {
            ERROR_SERVICE_DOES_NOT_EXIST => Availability::Value(None),
            ERROR_ACCESS_DENIED => Availability::PermissionRequired,
            code => Availability::Error(format!("The service couldn't be read (error {code})")),
        };
    }
    let service = Sc(service);
    let mut raw = RawStatus::default();
    // SAFETY: `raw` is a valid SERVICE_STATUS out parameter.
    if unsafe { QueryServiceStatus(service.0, &mut raw) } == 0 {
        return Availability::Error(format!("The service status couldn't be read (error {})", last_error()));
    }
    let state = match raw.current_state {
        SERVICE_RUNNING => RunState::Running,
        SERVICE_STOPPED => RunState::Stopped,
        _ => RunState::Changing,
    };
    Availability::Value(Some(ServiceStatus { state, start: start_type(&service) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_services_without_writing() {
        // The event log service runs on every Windows install.
        match status("EventLog") {
            Availability::Value(Some(s)) => assert_eq!(s.state, RunState::Running),
            other => panic!("{other:?}"),
        }
        assert_eq!(status("FixPointNoSuchService"), Availability::Value(None));
    }
}
