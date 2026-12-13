//! Disk activity: `\PhysicalDisk(*)\% Idle Time` through PDH. Active time is `100 − idle`,
//! which is what Task Manager's "Active time" graph shows. The busiest disk is reported.

use super::pdh::{open_counter, read_array, PdhCloseQuery, PdhCollectQueryData};

const COUNTER: &str = r"\PhysicalDisk(*)\% Idle Time";

#[derive(Default)]
pub(crate) struct DiskActiveTime {
    handles: Option<(isize, isize)>,
    failed: bool,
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
        let idle = read_array(query, counter).map_err(|e| format!("The disk activity counter {e}"))?;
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
