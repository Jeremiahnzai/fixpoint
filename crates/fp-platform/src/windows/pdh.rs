//! `\Processor Information(_Total)\% Processor Utility` through the Performance Data
//! Helper API. This is the counter Task Manager uses since Windows 10 1903; it accounts for
//! clock speed, so it differs from the classic "% Processor Time" under turbo or throttling.

use std::ptr;

use crate::common::CpuSource;

const ERROR_SUCCESS: u32 = 0;
const PDH_FMT_DOUBLE: u32 = 0x0000_0200;
/// Don't cap at 100: we clamp ourselves, like Task Manager does.
const PDH_FMT_NOCAP100: u32 = 0x0000_8000;
const COUNTER: &str = r"\Processor Information(_Total)\% Processor Utility";

/// `PDH_FMT_COUNTERVALUE`: a status DWORD followed by an 8-byte-aligned union.
#[repr(C)]
struct PdhFmtCounterValue {
    c_status: u32,
    double_value: f64,
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(data_source: *const u16, user_data: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user_data: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterValue(
        counter: isize,
        format: u32,
        counter_type: *mut u32,
        value: *mut PdhFmtCounterValue,
    ) -> u32;
    fn PdhCloseQuery(query: isize) -> u32;
}

#[derive(Default)]
pub(crate) struct ProcessorUtility {
    handles: Option<(isize, isize)>,
    failed: bool,
}

impl ProcessorUtility {
    fn open(&mut self) {
        if self.handles.is_some() || self.failed {
            return;
        }
        let path: Vec<u16> = COUNTER.encode_utf16().chain(std::iter::once(0)).collect();
        let mut query: isize = 0;
        let mut counter: isize = 0;
        // SAFETY: out-pointers are valid locals; `path` is NUL-terminated and outlives the call.
        unsafe {
            if PdhOpenQueryW(ptr::null(), 0, &mut query) != ERROR_SUCCESS {
                self.failed = true;
                return;
            }
            if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != ERROR_SUCCESS {
                PdhCloseQuery(query);
                self.failed = true;
                return;
            }
        }
        self.handles = Some((query, counter));
    }
}

impl CpuSource for ProcessorUtility {
    fn prime(&mut self) {
        self.open();
        if let Some((query, _)) = self.handles {
            // SAFETY: `query` is an open PDH query owned by `self`.
            unsafe {
                PdhCollectQueryData(query);
            }
        }
    }

    fn read(&mut self) -> Option<f64> {
        let (query, counter) = self.handles?;
        let mut value = PdhFmtCounterValue { c_status: 0, double_value: 0.0 };
        // SAFETY: handles are open and owned by `self`; `value` is a valid out-pointer with
        // the PDH_FMT_COUNTERVALUE layout.
        let status = unsafe {
            if PdhCollectQueryData(query) != ERROR_SUCCESS {
                return None;
            }
            PdhGetFormattedCounterValue(
                counter,
                PDH_FMT_DOUBLE | PDH_FMT_NOCAP100,
                ptr::null_mut(),
                &mut value,
            )
        };
        (status == ERROR_SUCCESS && value.c_status == ERROR_SUCCESS)
            .then_some(value.double_value.min(100.0))
    }
}

impl Drop for ProcessorUtility {
    fn drop(&mut self) {
        if let Some((query, _)) = self.handles.take() {
            // SAFETY: closing the query we opened; also frees its counters.
            unsafe {
                PdhCloseQuery(query);
            }
        }
    }
}
