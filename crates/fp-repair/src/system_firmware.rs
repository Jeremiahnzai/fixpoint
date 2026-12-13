//! Firmware updates from fwupd (Linux, spec §9), listed as advice. FixPoint asks the local
//! fwupd service which updates it knows of, only while driver lookups are allowed, and keeps
//! the answer for this session. It never downloads or installs firmware: the user does,
//! with their software app or `fwupdmgr update` (H2, H4, H6).

use std::sync::atomic::Ordering;
use std::sync::PoisonError;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use fp_model::{FirmwareSearch, FirmwareStatus, TrustedSource};

use crate::system::SystemHost;
use crate::system_drivers::LOOKUPS_OFF;

impl SystemHost {
    /// `None` on an OS without a firmware source.
    pub fn firmware_status(&self) -> Option<FirmwareStatus> {
        let source = self.firmware.as_ref()?;
        Some(FirmwareStatus {
            unavailable: source.available().err(),
            last: self.firmware_last.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        })
    }

    /// The Settings → Network entry for fwupd, where there is one.
    pub(crate) fn firmware_source_entry(&self) -> Option<TrustedSource> {
        let source = self.firmware.as_ref()?;
        Some(TrustedSource {
            name: "fwupd and the LVFS".into(),
            detail: "Firmware updates the fwupd service on this PC already knows of, from the Linux Vendor Firmware Service and any other source your system has set up. FixPoint lists them; you install them with your software app or `fwupdmgr update`.".into(),
            available: source.available().is_ok(),
        })
    }

    /// Asks fwupd which firmware updates it has. Refused while lookups are off.
    pub fn firmware_search(&self) -> Result<FirmwareSearch, String> {
        let source = self.firmware.as_ref().ok_or("This operating system has no firmware source FixPoint asks.")?;
        source.available()?;
        if !self.lookups.load(Ordering::Relaxed) {
            return Err(LOOKUPS_OFF.into());
        }
        let started = Instant::now();
        let updates = source.updates()?;
        let search = FirmwareSearch {
            updates,
            searched_unix_ms: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64),
            duration_ms: started.elapsed().as_millis() as f64,
        };
        *self.firmware_last.lock().unwrap_or_else(PoisonError::into_inner) = Some(search.clone());
        Ok(search)
    }
}
