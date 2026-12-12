//! Power plan and the Settings "Power mode" slider, read-only. The slider's overlay is read
//! through `PowerGetEffectiveOverlayScheme`, looked up at run time because older Windows
//! builds don't export it (a static import would stop the app from starting there).

use std::ffi::c_void;
use std::ptr;

use fp_model::Availability;

use super::ffi::wide;
use crate::{PowerMode, PowerProfile};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> Guid {
    Guid { d1, d2, d3, d4 }
}

pub(crate) const PLAN_POWER_SAVER: Guid =
    guid(0xa184_1308, 0x3541, 0x4fab, [0xbc, 0x81, 0xf7, 0x15, 0x56, 0xf2, 0x0b, 0x4a]);
pub(crate) const PLAN_BALANCED: Guid =
    guid(0x381b_4222, 0xf694, 0x41f0, [0x96, 0x85, 0xff, 0x5b, 0xb2, 0x60, 0xdf, 0x2e]);
pub(crate) const PLAN_HIGH_PERFORMANCE: Guid =
    guid(0x8c5e_7fda, 0xe8bf, 0x4a96, [0x9a, 0x85, 0xa6, 0xe2, 0x3a, 0x8c, 0x63, 0x5c]);
pub(crate) const PLAN_ULTIMATE: Guid =
    guid(0xe9a4_2b02, 0xd5df, 0x448d, [0xaa, 0x00, 0x03, 0xf1, 0x47, 0x49, 0xeb, 0x61]);
pub(crate) const MODE_BEST_EFFICIENCY: Guid =
    guid(0x961c_c777, 0x2547, 0x4f9d, [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a]);
pub(crate) const MODE_BETTER_BATTERY: Guid =
    guid(0x3af9_b8d9, 0x7c97, 0x431d, [0xad, 0x78, 0x34, 0xa8, 0xbf, 0xea, 0x43, 0x9f]);
pub(crate) const MODE_BEST_PERFORMANCE: Guid =
    guid(0xded5_74b5, 0x45a0, 0x4f42, [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38]);
/// No overlay: the slider is on "Balanced".
pub(crate) const MODE_BALANCED: Guid = guid(0, 0, 0, [0; 8]);

const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
type OverlayFn = unsafe extern "system" fn(*mut Guid) -> u32;

#[link(name = "powrprof")]
extern "system" {
    fn PowerGetActiveScheme(root: isize, active: *mut *mut Guid) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
    fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *mut c_void;
    fn FreeLibrary(module: isize) -> i32;
}

fn active_plan() -> Option<Guid> {
    let mut p: *mut Guid = ptr::null_mut();
    // SAFETY: on success Windows allocates the GUID with LocalAlloc; it's copied, then freed.
    unsafe {
        if PowerGetActiveScheme(0, &mut p) != 0 || p.is_null() {
            return None;
        }
        let g = *p;
        LocalFree(p.cast());
        Some(g)
    }
}

fn active_overlay() -> Option<Guid> {
    let lib = wide("powrprof.dll");
    // SAFETY: the module handle is checked and released; the export's signature is
    // `DWORD PowerGetEffectiveOverlayScheme(GUID*)` (powersetting.h).
    unsafe {
        let module = LoadLibraryExW(lib.as_ptr(), 0, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if module == 0 {
            return None;
        }
        let f = GetProcAddress(module, c"PowerGetEffectiveOverlayScheme".as_ptr().cast());
        let out = if f.is_null() {
            None
        } else {
            let f = std::mem::transmute::<*mut c_void, OverlayFn>(f);
            let mut g = Guid::default();
            (f(&mut g) == 0).then_some(g)
        };
        FreeLibrary(module);
        out
    }
}

fn mode(profile: PowerProfile, label: &str, source: &'static str) -> PowerMode {
    PowerMode { profile, label: label.to_owned(), source }
}

/// The plan wins when it's "Power saver"; otherwise the slider decides, then the plan.
pub(crate) fn classify(plan: Option<Guid>, overlay: Option<Guid>) -> Option<PowerMode> {
    const PLAN: &str = "Power plan";
    const SLIDER: &str = "Power mode setting";
    if plan == Some(PLAN_POWER_SAVER) {
        return Some(mode(PowerProfile::Saver, "Power saver plan", PLAN));
    }
    match overlay {
        Some(g) if g == MODE_BEST_EFFICIENCY => {
            return Some(mode(PowerProfile::Saver, "Best power efficiency", SLIDER));
        }
        Some(g) if g == MODE_BETTER_BATTERY => return Some(mode(PowerProfile::Balanced, "Better battery", SLIDER)),
        Some(g) if g == MODE_BEST_PERFORMANCE => {
            return Some(mode(PowerProfile::Performance, "Best performance", SLIDER));
        }
        Some(g) if g == MODE_BALANCED && plan == Some(PLAN_BALANCED) => {
            return Some(mode(PowerProfile::Balanced, "Balanced", SLIDER));
        }
        _ => {}
    }
    plan.map(|p| {
        if p == PLAN_BALANCED {
            mode(PowerProfile::Balanced, "Balanced plan", PLAN)
        } else if p == PLAN_HIGH_PERFORMANCE {
            mode(PowerProfile::Performance, "High performance plan", PLAN)
        } else if p == PLAN_ULTIMATE {
            mode(PowerProfile::Performance, "Ultimate performance plan", PLAN)
        } else {
            mode(PowerProfile::Other, "Custom power plan", PLAN)
        }
    })
}

pub(crate) fn power_mode() -> Availability<PowerMode> {
    classify(active_plan(), active_overlay())
        .map_or_else(|| Availability::Error("Windows didn't report the active power plan".into()), Availability::Value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_table() {
        let p = |plan, overlay| classify(plan, overlay).map(|m| m.profile);
        assert_eq!(p(Some(PLAN_POWER_SAVER), Some(MODE_BEST_PERFORMANCE)), Some(PowerProfile::Saver));
        assert_eq!(p(Some(PLAN_BALANCED), Some(MODE_BEST_EFFICIENCY)), Some(PowerProfile::Saver));
        assert_eq!(p(Some(PLAN_BALANCED), Some(MODE_BEST_PERFORMANCE)), Some(PowerProfile::Performance));
        assert_eq!(p(Some(PLAN_BALANCED), Some(MODE_BALANCED)), Some(PowerProfile::Balanced));
        assert_eq!(p(Some(PLAN_BALANCED), Some(MODE_BETTER_BATTERY)), Some(PowerProfile::Balanced));
        assert_eq!(p(Some(PLAN_HIGH_PERFORMANCE), None), Some(PowerProfile::Performance));
        assert_eq!(p(Some(PLAN_ULTIMATE), Some(MODE_BALANCED)), Some(PowerProfile::Performance));
        assert_eq!(p(Some(guid(1, 2, 3, [4; 8])), None), Some(PowerProfile::Other));
        assert_eq!(p(None, None), None);
    }

    #[test]
    fn reads_this_pc() {
        assert!(power_mode().is_available(), "{:?}", power_mode());
    }
}
