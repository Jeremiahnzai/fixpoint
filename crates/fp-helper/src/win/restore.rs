//! Creates a System Restore point before a medium-risk repair (H5), with
//! `SRSetRestorePointW` (srclient.dll, looked up at run time). If System Protection is off
//! or Windows refuses, the reason is returned and the app asks the user what to do.

use std::ffi::c_void;

use fp_model::helper::HelperEvent;

use super::done;
use super::ffi::Library;

const BEGIN_SYSTEM_CHANGE: u32 = 100;
const END_SYSTEM_CHANGE: u32 = 101;
const MODIFY_SETTINGS: u32 = 12;
const COINIT_MULTITHREADED: u32 = 0;
const RPC_C_AUTHN_LEVEL_PKT_PRIVACY: u32 = 6;
const RPC_C_IMP_LEVEL_IDENTIFY: u32 = 2;
const ERROR_SERVICE_DISABLED: u32 = 1058;

/// `RESTOREPOINTINFOW` (SRRestorePtAPI.h, packed to 1 byte). Only Windows reads it.
#[repr(C, packed)]
#[allow(dead_code)]
struct Info {
    event_type: u32,
    restore_type: u32,
    sequence: i64,
    description: [u16; 256],
}

/// `STATEMGRSTATUS` (packed to 1 byte).
#[repr(C, packed)]
#[derive(Default)]
struct State {
    status: u32,
    sequence: i64,
}

type SetRestorePoint = unsafe extern "system" fn(*const Info, *mut State) -> i32;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    #[allow(clippy::too_many_arguments)]
    fn CoInitializeSecurity(
        desc: *mut c_void,
        auth_count: i32,
        auth: *mut c_void,
        reserved1: *mut c_void,
        authn_level: u32,
        imp_level: u32,
        auth_list: *mut c_void,
        capabilities: u32,
        reserved3: *mut c_void,
    ) -> i32;
}

fn info(event_type: u32, restore_type: u32, sequence: i64, text: &str) -> Info {
    let mut description = [0u16; 256];
    for (d, u) in description.iter_mut().zip(text.encode_utf16().take(255)) {
        *d = u;
    }
    Info { event_type, restore_type, sequence, description }
}

pub fn create(description: &str) -> HelperEvent {
    let Some(lib) = Library::system("srclient.dll") else {
        return done(false, "System Restore isn't available on this edition of Windows.", false);
    };
    let Some(f) = lib.get(c"SRSetRestorePointW") else {
        return done(false, "System Restore isn't available on this edition of Windows.", false);
    };
    // SAFETY: the export's documented signature (SRRestorePtAPI.h).
    let set = unsafe { std::mem::transmute::<*mut c_void, SetRestorePoint>(f) };
    // SAFETY: COM set-up as Microsoft's sample does, so the System Restore service can call
    // back into this process. Failure here is not fatal; the call below reports its own.
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
        CoInitializeSecurity(
            std::ptr::null_mut(),
            -1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            RPC_C_AUTHN_LEVEL_PKT_PRIVACY,
            RPC_C_IMP_LEVEL_IDENTIFY,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        );
    }
    let begin = info(BEGIN_SYSTEM_CHANGE, MODIFY_SETTINGS, 0, description);
    let mut state = State::default();
    // SAFETY: pointers to structs we own, laid out as the API expects.
    let ok = unsafe { set(&begin, &mut state) } != 0;
    let (status, sequence) = (state.status, state.sequence);
    if !ok {
        let why = if status == ERROR_SERVICE_DISABLED {
            "System Protection is turned off for the system drive".to_owned()
        } else {
            std::io::Error::from_raw_os_error(status as i32).to_string()
        };
        return done(false, why, false);
    }
    let end = info(END_SYSTEM_CHANGE, 0, sequence, "");
    let mut end_state = State::default();
    // SAFETY: as above.
    unsafe {
        set(&end, &mut end_state);
    }
    done(
        true,
        format!("Restore point ready (number {sequence}). If Windows made one in the last 24 hours, it keeps that one instead."),
        false,
    )
}
