//! Whether each Wi-Fi adapter is connected, from the interface table. Virtual adapters
//! (Wi-Fi Direct, hotspot) are left out so a connected hotspot doesn't count as Wi-Fi.

use fp_model::Availability;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

/// `IF_TYPE_IEEE80211`.
const WIFI: u32 = 71;
/// `MediaConnectStateConnected`.
const CONNECTED: i32 = 1;

pub(crate) fn links() -> Availability<Vec<bool>> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: GetIfTable2 allocates the table and stores its address in `table`.
    let status = unsafe { GetIfTable2(&mut table) };
    if status.is_err() || table.is_null() {
        return Availability::Error(format!("The network interface list couldn't be read (error {})", status.0));
    }
    // SAFETY: on success `table` points at NumEntries rows; they're read before FreeMibTable.
    let out = unsafe {
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let out: Vec<bool> = rows
            .iter()
            .filter(|r| r.Type == WIFI)
            .filter(|r| {
                let len = r.Description.iter().position(|c| *c == 0).unwrap_or(r.Description.len());
                let desc = String::from_utf16_lossy(&r.Description[..len]).to_lowercase();
                !desc.contains("virtual") && !desc.contains("wi-fi direct")
            })
            .map(|r| r.MediaConnectState.0 == CONNECTED)
            .collect();
        FreeMibTable(table.cast());
        out
    };
    Availability::Value(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_interface_table() {
        // CI runners have no Wi-Fi: an empty list is a valid answer, an error isn't.
        assert!(super::links().is_available());
    }
}
