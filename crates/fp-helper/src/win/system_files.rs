//! System-file repair: scan the component store, repair it, run System File Checker, then
//! check the store again. The checks use the DISM API (dismapi.dll), whose health states are
//! numbers, so the verdict doesn't depend on the display language. Progress comes from
//! DISM's callback and from sfc's own percentages.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use fp_model::helper::HelperEvent;

use super::ffi::{wide, Library};
use super::{done, exec};
use crate::events;

/// `DISM_ONLINE_IMAGE`: the running Windows installation.
const ONLINE: &str = "DISM_{53BFAE52-B167-4E2F-A258-0A37B57FF845}";
const LOG_ERRORS: u32 = 0;
/// `ERROR_SUCCESS_REBOOT_REQUIRED`, returned as a success code.
const REBOOT_REQUIRED: i32 = 3010;

type Progress = unsafe extern "system" fn(u32, u32, *mut c_void);
type Initialize = unsafe extern "system" fn(u32, *const u16, *const u16) -> i32;
type OpenSession = unsafe extern "system" fn(*const u16, *const u16, *const u16, *mut u32) -> i32;
type CheckHealth = unsafe extern "system" fn(u32, i32, isize, Option<Progress>, *mut c_void, *mut i32) -> i32;
type RestoreHealth = unsafe extern "system" fn(u32, *const *const u16, u32, i32, isize, Option<Progress>, *mut c_void) -> i32;
type CloseSession = unsafe extern "system" fn(u32) -> i32;
type Shutdown = unsafe extern "system" fn() -> i32;

/// Last whole percentage reported, so the callback doesn't flood the progress file.
static LAST: AtomicU32 = AtomicU32::new(u32::MAX);

unsafe extern "system" fn on_progress(current: u32, total: u32, _user: *mut c_void) {
    if total == 0 {
        return;
    }
    let pct = (u64::from(current) * 100 / u64::from(total)).min(100) as u32;
    if LAST.swap(pct, Ordering::Relaxed) != pct {
        events::progress(Some(pct as f32), &format!("{pct}%"));
    }
}

struct Dism {
    _lib: Library,
    session: u32,
    check: CheckHealth,
    restore: RestoreHealth,
    close: CloseSession,
    shutdown: Shutdown,
}

impl Drop for Dism {
    fn drop(&mut self) {
        // SAFETY: closing the session this value opened, then shutting the API down once.
        unsafe {
            (self.close)(self.session);
            (self.shutdown)();
        }
    }
}

fn hr(code: i32) -> String {
    format!("0x{:08x}", code as u32)
}

impl Dism {
    fn open() -> Result<Dism, String> {
        let lib = Library::system("dismapi.dll").ok_or("The DISM API isn't available on this PC")?;
        let get = |name: &std::ffi::CStr| lib.get(name).ok_or_else(|| format!("DISM is missing {}", name.to_string_lossy()));
        // SAFETY: each export is transmuted to its documented signature (dismapi.h).
        let (init, open, check, restore, close, shutdown) = unsafe {
            (
                std::mem::transmute::<*mut c_void, Initialize>(get(c"DismInitialize")?),
                std::mem::transmute::<*mut c_void, OpenSession>(get(c"DismOpenSession")?),
                std::mem::transmute::<*mut c_void, CheckHealth>(get(c"DismCheckImageHealth")?),
                std::mem::transmute::<*mut c_void, RestoreHealth>(get(c"DismRestoreImageHealth")?),
                std::mem::transmute::<*mut c_void, CloseSession>(get(c"DismCloseSession")?),
                std::mem::transmute::<*mut c_void, Shutdown>(get(c"DismShutdown")?),
            )
        };
        // SAFETY: documented calls with NUL-terminated strings or nulls.
        unsafe {
            let code = init(LOG_ERRORS, std::ptr::null(), std::ptr::null());
            if code < 0 {
                return Err(format!("DISM couldn't start (error {}). Another DISM or update may be running.", hr(code)));
            }
            let image = wide(ONLINE);
            let mut session = 0u32;
            let code = open(image.as_ptr(), std::ptr::null(), std::ptr::null(), &mut session);
            if code < 0 {
                shutdown();
                return Err(format!("DISM couldn't open Windows (error {}).", hr(code)));
            }
            Ok(Dism { _lib: lib, session, check, restore, close, shutdown })
        }
    }

    /// `Some(true)` healthy, `Some(false)` repairable or not repairable.
    fn health(&self, scan: bool) -> Result<(bool, &'static str), String> {
        let mut state = -1i32;
        LAST.store(u32::MAX, Ordering::Relaxed);
        // SAFETY: a valid session; no cancel event; the callback ignores its user pointer.
        let code = unsafe {
            (self.check)(self.session, i32::from(scan), 0, Some(on_progress as Progress), std::ptr::null_mut(), &mut state)
        };
        if code < 0 {
            return Err(format!("DISM couldn't check the component store (error {}).", hr(code)));
        }
        Ok(match state {
            0 => (true, "No component store corruption found"),
            1 => (false, "Component store corruption found; it can be repaired"),
            _ => (false, "Component store corruption found that DISM can't repair"),
        })
    }

    fn repair(&self) -> Result<bool, String> {
        LAST.store(u32::MAX, Ordering::Relaxed);
        // SAFETY: a valid session; no source paths (Windows Update is used); no cancel event.
        let code = unsafe { (self.restore)(self.session, std::ptr::null(), 0, 0, 0, Some(on_progress as Progress), std::ptr::null_mut()) };
        match code {
            REBOOT_REQUIRED => Ok(true),
            c if c >= 0 => Ok(false),
            c => Err(format!("DISM couldn't repair the component store (error {}).", hr(c))),
        }
    }
}

fn check(dism: &Dism, stage: &str, scan: bool) -> Option<bool> {
    match dism.health(scan) {
        Ok((healthy, text)) => {
            events::health(stage, Some(healthy), text);
            Some(healthy)
        }
        Err(e) => {
            events::health(stage, None, &e);
            None
        }
    }
}

/// Runs `sfc /scannow`, relaying its percentage. Returns its last message and exit code.
fn sfc() -> Result<(String, i64), String> {
    let mut last = String::new();
    let code = exec::run_streamed("sfc.exe", &["/scannow"], |line| match exec::percent(line) {
        Some(p) => events::progress(Some(p), line),
        None => last = line.to_owned(),
    })?;
    Ok((last, code))
}

pub fn run() -> HelperEvent {
    events::step("read");
    let dism = match Dism::open() {
        Ok(d) => d,
        Err(e) => {
            events::health("before", None, &e);
            return done(false, e, false);
        }
    };
    let before = check(&dism, "before", true);
    events::step("dism");
    let (mut ok, mut restart, mut notes) = (true, false, Vec::new());
    match dism.repair() {
        Ok(r) => {
            restart |= r;
            notes.push("DISM finished".to_owned());
        }
        Err(e) => {
            ok = false;
            notes.push(e);
        }
    }
    events::step("sfc");
    match sfc() {
        Ok((last, code)) => {
            if !last.is_empty() {
                events::line(&last);
            }
            notes.push(format!("System File Checker finished (exit code {code})"));
        }
        Err(e) => {
            ok = false;
            notes.push(e);
        }
    }
    events::progress(None, "Checking the component store again");
    let after = check(&dism, "after", false);
    if before == Some(false) && after == Some(false) {
        notes.push("The component store still reports corruption".into());
    }
    done(ok, notes.join(". ") + ".", restart)
}
