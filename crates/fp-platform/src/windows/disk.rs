//! Disk activity: `\PhysicalDisk(*)\% Idle Time` through PDH. Active time is `100 − idle`,
//! which is what Task Manager's "Active time" graph shows. The busiest disk is reported.

use std::ptr;

use super::pdh::{
    open_counter, PdhCloseQuery, PdhCollectQueryData, PdhFmtCounterValueItem, PdhGetFormattedCounterArrayW,
    ERROR_SUCCESS, PDH_FMT_DOUBLE,
};

const COUNTER: &str = r"\PhysicalDisk(*)\% Idle Time";
const PDH_MORE_DATA: u32 = 0x8000_07D2;
/// `PDH_CSTATUS_VALID_DATA` and `PDH_CSTATUS_NEW_DATA` both carry a usable value.
const MAX_GOOD_STATUS: u32 = 1;

#[derive(Default)]
pub(crate) struct DiskActiveTime {
    handles: Option<(isize, isize)>,
    failed: bool,
}

/// Reads a NUL-terminated UTF-16 string.
///
/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string.
unsafe fn wide_str(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    // SAFETY: the caller guarantees a terminator, so every read up to it is in bounds.
    unsafe {
        while *p.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }
}

/// Busiest disk's active time from `(instance, idle %)` pairs, ignoring the `_Total` instance.
pub(crate) fn busiest(idle: &[(String, f64)]) -> Option<f64> {
    idle.iter()
        .filter(|(name, v)| name != "_Total" && v.is_finite())
        .map(|(_, v)| 100.0 - v.clamp(0.0, 100.0))
        .reduce(f64::max)
}

impl DiskActiveTime {
    pub(crate) fn prime(&mut self) {
        if self.handles.is_none() && !self.failed {
            self.handles = open_counter(COUNTER);
            self.failed = self.handles.is_none();
        }
        if let Some((query, _)) = self.handles {
            // SAFETY: `query` is an open PDH query owned by `self`.
            unsafe {
                PdhCollectQueryData(query);
            }
        }
    }

    /// `Err` with a reason when the counter can't be read.
    pub(crate) fn read(&mut self) -> Result<f64, String> {
        let Some((query, counter)) = self.handles else {
            return Err("The disk activity counter isn't available on this PC".into());
        };
        let mut idle: Vec<(String, f64)> = Vec::new();
        // SAFETY: handles are open and owned by `self`. The first call only reports the buffer
        // size; the buffer is 8-byte aligned (`u64`) and at least that size, and PDH writes
        // `count` items followed by their name strings into it.
        unsafe {
            if PdhCollectQueryData(query) != ERROR_SUCCESS {
                return Err("The disk activity counter couldn't be read".into());
            }
            let (mut size, mut count) = (0u32, 0u32);
            let status = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, ptr::null_mut());
            if status != PDH_MORE_DATA || size == 0 {
                return Err("The disk activity counter returned no disks".into());
            }
            let mut buf = vec![0u64; (size as usize).div_ceil(8)];
            let items = buf.as_mut_ptr().cast::<PdhFmtCounterValueItem>();
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) != ERROR_SUCCESS {
                return Err("The disk activity counter couldn't be read".into());
            }
            for item in std::slice::from_raw_parts(items, count as usize) {
                if item.value.c_status <= MAX_GOOD_STATUS {
                    idle.push((wide_str(item.name), item.value.double_value));
                }
            }
        }
        busiest(&idle).ok_or_else(|| "No physical disk reported its activity".into())
    }
}

impl Drop for DiskActiveTime {
    fn drop(&mut self) {
        if let Some((query, _)) = self.handles.take() {
            // SAFETY: closing the query we opened; also frees its counter.
            unsafe {
                PdhCloseQuery(query);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busiest_ignores_total() {
        let v = [("_Total".to_string(), 0.0), ("0 C:".to_string(), 70.0), ("1 D:".to_string(), 95.0)];
        assert_eq!(busiest(&v), Some(30.0));
        assert_eq!(busiest(&[("_Total".to_string(), 10.0)]), None);
    }

    #[test]
    fn reads_this_pc() {
        let mut d = DiskActiveTime::default();
        d.prime();
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Ok(v) = d.read() {
            assert!((0.0..=100.0).contains(&v), "{v}");
        }
    }
}
