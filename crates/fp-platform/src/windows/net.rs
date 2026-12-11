//! Network byte counters for the hardware adapters only, read with `GetIfEntry2` per
//! interface. sysinfo's refresh walks every interface (dozens of filter and virtual ones
//! on Windows) and re-reads all adapter addresses each time, which is far costlier at 1 Hz.

use std::collections::HashMap;

use windows::Win32::NetworkManagement::IpHelper::{GetIfEntry2, MIB_IF_ROW2};

use super::wmi_info;
use crate::common::{NetDelta, NetSource};

/// Re-list hardware adapters every 300 reads (5 minutes at 1 Hz) so a newly plugged-in one counts.
const RESOLVE_EVERY: u32 = 300;

#[derive(Default)]
pub(crate) struct HardwareCounters {
    indices: Vec<u32>,
    last: HashMap<u32, (u64, u64)>,
    reads: u32,
}

/// Cumulative (received, sent) bytes for one interface.
fn read(index: u32) -> Option<(u64, u64)> {
    // SAFETY: MIB_IF_ROW2 is plain old data, so all-zero is a valid value. GetIfEntry2 reads
    // InterfaceIndex and fills the rest of a row we own; it keeps no pointer to it.
    let mut row: MIB_IF_ROW2 = unsafe { std::mem::zeroed() };
    row.InterfaceIndex = index;
    let status = unsafe { GetIfEntry2(&mut row) };
    status.is_ok().then_some((row.InOctets, row.OutOctets))
}

/// Sum of increases since `last`; interfaces seen for the first time contribute nothing.
fn sum_deltas(last: &HashMap<u32, (u64, u64)>, current: &HashMap<u32, (u64, u64)>) -> Option<(u64, u64)> {
    let mut total: Option<(u64, u64)> = None;
    for (index, (rx, tx)) in current {
        if let Some((prev_rx, prev_tx)) = last.get(index) {
            let (sum_rx, sum_tx) = total.unwrap_or((0, 0));
            total = Some((
                sum_rx.saturating_add(rx.saturating_sub(*prev_rx)),
                sum_tx.saturating_add(tx.saturating_sub(*prev_tx)),
            ));
        }
    }
    total
}

impl NetSource for HardwareCounters {
    fn deltas(&mut self) -> NetDelta {
        let resolve = self.reads.is_multiple_of(RESOLVE_EVERY);
        self.reads = self.reads.wrapping_add(1);
        if resolve {
            if let Some(indices) = wmi_info::hardware_adapter_indices() {
                self.indices = indices;
            }
        }
        let current: HashMap<u32, (u64, u64)> =
            self.indices.iter().filter_map(|&i| read(i).map(|c| (i, c))).collect();
        if current.is_empty() {
            self.last.clear();
            return NetDelta::Failed;
        }
        let deltas = sum_deltas(&self.last, &current);
        self.last = current;
        match deltas {
            Some((rx, tx)) => NetDelta::Bytes(rx, tx),
            None => NetDelta::Baseline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_only_interfaces_seen_before() {
        let last = HashMap::from([(1, (100, 50)), (2, (10, 10))]);
        let now = HashMap::from([(1, (160, 70)), (2, (15, 10)), (3, (9_999, 9_999))]);
        assert_eq!(sum_deltas(&last, &now), Some((65, 20)));
        assert_eq!(sum_deltas(&HashMap::new(), &now), None);
        // A counter that went backwards (adapter reset) counts as 0, never as a huge number.
        assert_eq!(sum_deltas(&now, &last), Some((0, 0)));
    }

    /// Real counters on the CI runner: a baseline, then byte deltas (or an honest failure).
    #[test]
    fn reads_this_machine() {
        let mut c = HardwareCounters::default();
        match c.deltas() {
            NetDelta::Baseline => assert!(matches!(c.deltas(), NetDelta::Bytes(..))),
            NetDelta::Failed => eprintln!("no hardware adapters readable on this machine"),
            NetDelta::Bytes(..) => panic!("first read must be a baseline"),
        }
    }
}
