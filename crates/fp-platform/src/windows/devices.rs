//! Present devices through SetupAPI, the same source as Device Manager: name, class,
//! hardware IDs, node status and problem code, and the driver's version, date and
//! provider. Disabled devices are still "present" (problem code 22). Read-only.
//! Hand-written declarations like `ffi.rs`.

use std::ptr;

use fp_model::DriverDetails;

use crate::devices::{RawCondition, RawDevice};

// Fields are only read by the OS.
#[allow(dead_code)]
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[allow(dead_code)]
#[repr(C)]
struct DevPropKey {
    fmtid: Guid,
    pid: u32,
}

#[allow(dead_code)]
#[repr(C)]
struct SpDevinfoData {
    cb_size: u32,
    class_guid: Guid,
    dev_inst: u32,
    reserved: usize,
}

type Hdevinfo = isize;

const INVALID_HANDLE: Hdevinfo = -1;
const DIGCF_PRESENT: u32 = 0x2;
const DIGCF_ALLCLASSES: u32 = 0x4;
const ERROR_NO_MORE_ITEMS: u32 = 259;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const DN_STARTED: u32 = 0x0000_0008;
const DN_HAS_PROBLEM: u32 = 0x0000_0400;
const DEVPROP_TYPE_UINT32: u32 = 0x7;
const DEVPROP_TYPE_FILETIME: u32 = 0x10;
const DEVPROP_TYPE_STRING: u32 = 0x12;
const DEVPROP_TYPE_STRING_LIST: u32 = 0x2012;

const fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Guid {
    Guid { data1, data2, data3, data4 }
}

const DEVICE_GENERAL: Guid = guid(0xa45c_254e, 0xdf1c, 0x4efd, [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0]);
const DEVICE_NODE: Guid = guid(0x4340_a6c5, 0x93fa, 0x4706, [0x97, 0x2c, 0x7b, 0x64, 0x80, 0x08, 0xa5, 0xa7]);
const DEVICE_DRIVER: Guid = guid(0xa8b8_65dd, 0x2e3d, 0x4094, [0xad, 0x97, 0xe5, 0x93, 0xa7, 0x0c, 0x75, 0xd6]);
const DEVICE_INSTANCE: Guid = guid(0x78c3_4fc8, 0x104a, 0x4aca, [0x9e, 0xa4, 0x52, 0x4d, 0x52, 0x99, 0x6e, 0x57]);

const DESC: DevPropKey = DevPropKey { fmtid: DEVICE_GENERAL, pid: 2 };
const HARDWARE_IDS: DevPropKey = DevPropKey { fmtid: DEVICE_GENERAL, pid: 3 };
const COMPATIBLE_IDS: DevPropKey = DevPropKey { fmtid: DEVICE_GENERAL, pid: 4 };
const CLASS: DevPropKey = DevPropKey { fmtid: DEVICE_GENERAL, pid: 9 };
const FRIENDLY_NAME: DevPropKey = DevPropKey { fmtid: DEVICE_GENERAL, pid: 14 };
const NODE_STATUS: DevPropKey = DevPropKey { fmtid: DEVICE_NODE, pid: 2 };
const PROBLEM_CODE: DevPropKey = DevPropKey { fmtid: DEVICE_NODE, pid: 3 };
const DRIVER_DATE: DevPropKey = DevPropKey { fmtid: DEVICE_DRIVER, pid: 2 };
const DRIVER_VERSION: DevPropKey = DevPropKey { fmtid: DEVICE_DRIVER, pid: 3 };
const DRIVER_INF_PATH: DevPropKey = DevPropKey { fmtid: DEVICE_DRIVER, pid: 5 };
const DRIVER_PROVIDER: DevPropKey = DevPropKey { fmtid: DEVICE_DRIVER, pid: 9 };
const INSTANCE_ID: DevPropKey = DevPropKey { fmtid: DEVICE_INSTANCE, pid: 256 };

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(class: *const Guid, enumerator: *const u16, parent: isize, flags: u32) -> Hdevinfo;
    fn SetupDiEnumDeviceInfo(set: Hdevinfo, index: u32, data: *mut SpDevinfoData) -> i32;
    fn SetupDiGetDevicePropertyW(
        set: Hdevinfo,
        data: *const SpDevinfoData,
        key: *const DevPropKey,
        kind: *mut u32,
        buffer: *mut u8,
        size: u32,
        required: *mut u32,
        flags: u32,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(set: Hdevinfo) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

/// A device information set, destroyed on drop.
struct DevInfoSet(Hdevinfo);

impl Drop for DevInfoSet {
    fn drop(&mut self) {
        // SAFETY: destroying a set this wrapper created and owns.
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

/// One property as (type, raw bytes), or `None` if the device doesn't have it.
fn property(set: &DevInfoSet, dev: &SpDevinfoData, key: &DevPropKey) -> Option<(u32, Vec<u8>)> {
    let (mut kind, mut required) = (0u32, 0u32);
    // SAFETY: a null buffer of size 0 asks only for the required size; pointers are valid.
    let ok = unsafe { SetupDiGetDevicePropertyW(set.0, dev, key, &mut kind, ptr::null_mut(), 0, &mut required, 0) };
    // SAFETY: reads this thread's last-error value; no preconditions.
    if ok == 0 && unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut buf = vec![0u8; required as usize];
    // SAFETY: `buf` has exactly `required` bytes and outlives the call.
    let ok = unsafe {
        SetupDiGetDevicePropertyW(set.0, dev, key, &mut kind, buf.as_mut_ptr(), required, &mut required, 0)
    };
    (ok != 0).then_some((kind, buf))
}

fn utf16(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect()
}

fn string(set: &DevInfoSet, dev: &SpDevinfoData, key: &DevPropKey) -> Option<String> {
    let (kind, bytes) = property(set, dev, key)?;
    if kind != DEVPROP_TYPE_STRING {
        return None;
    }
    let s = String::from_utf16_lossy(&utf16(&bytes)).trim_end_matches('\0').trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn string_list(set: &DevInfoSet, dev: &SpDevinfoData, key: &DevPropKey) -> Vec<String> {
    match property(set, dev, key) {
        Some((DEVPROP_TYPE_STRING_LIST, bytes)) => String::from_utf16_lossy(&utf16(&bytes))
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

fn uint(set: &DevInfoSet, dev: &SpDevinfoData, key: &DevPropKey) -> Option<u32> {
    match property(set, dev, key) {
        Some((DEVPROP_TYPE_UINT32, b)) if b.len() >= 4 => Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        _ => None,
    }
}

/// A FILETIME (100 ns ticks since 1601-01-01) as `YYYY-MM-DD`.
fn filetime_date(set: &DevInfoSet, dev: &SpDevinfoData, key: &DevPropKey) -> Option<String> {
    match property(set, dev, key) {
        Some((DEVPROP_TYPE_FILETIME, b)) if b.len() >= 8 => {
            let ticks = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            date_from_filetime(ticks)
        }
        _ => None,
    }
}

/// Days since 1601-01-01 → civil date (Howard Hinnant's algorithm, shifted to 1970).
pub(crate) fn date_from_filetime(ticks: u64) -> Option<String> {
    const TICKS_PER_DAY: u64 = 864_000_000_000;
    const DAYS_1601_TO_1970: i64 = 134_774;
    let days = i64::try_from(ticks / TICKS_PER_DAY).ok()? - DAYS_1601_TO_1970;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (1980..=2200).contains(&year).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

fn condition(status: Option<u32>, problem: Option<u32>) -> RawCondition {
    let status = status.unwrap_or(0);
    match problem {
        Some(code) if code != 0 && status & DN_HAS_PROBLEM != 0 => RawCondition::Problem(code),
        _ if status & DN_STARTED != 0 => RawCondition::Working,
        _ => RawCondition::NotStarted,
    }
}

/// Every present device, including disabled ones.
pub(crate) fn present_devices() -> Result<Vec<RawDevice>, String> {
    // SAFETY: null class, enumerator and parent are allowed with DIGCF_ALLCLASSES.
    let handle = unsafe { SetupDiGetClassDevsW(ptr::null(), ptr::null(), 0, DIGCF_PRESENT | DIGCF_ALLCLASSES) };
    if handle == INVALID_HANDLE {
        // SAFETY: reads this thread's last-error value; no preconditions.
        return Err(format!("The device list couldn't be opened (error {})", unsafe { GetLastError() }));
    }
    let set = DevInfoSet(handle);
    let mut out = Vec::new();
    for index in 0u32.. {
        let mut dev = SpDevinfoData {
            cb_size: size_of::<SpDevinfoData>() as u32,
            class_guid: guid(0, 0, 0, [0; 8]),
            dev_inst: 0,
            reserved: 0,
        };
        // SAFETY: `dev.cb_size` is set as the API requires; `dev` outlives the call.
        if unsafe { SetupDiEnumDeviceInfo(set.0, index, &mut dev) } == 0 {
            // SAFETY: reads this thread's last-error value; no preconditions.
            if unsafe { GetLastError() } == ERROR_NO_MORE_ITEMS {
                break;
            }
            continue;
        }
        let Some(instance_id) = string(&set, &dev, &INSTANCE_ID) else { continue };
        let name = string(&set, &dev, &FRIENDLY_NAME)
            .or_else(|| string(&set, &dev, &DESC))
            .unwrap_or_else(|| "Unknown device".to_owned());
        let version = string(&set, &dev, &DRIVER_VERSION);
        let date = filetime_date(&set, &dev, &DRIVER_DATE);
        let provider = string(&set, &dev, &DRIVER_PROVIDER);
        let driver = (version.is_some() || date.is_some() || provider.is_some())
            .then_some(DriverDetails { version, date, provider });
        out.push(RawDevice {
            instance_id,
            name,
            class_name: string(&set, &dev, &CLASS).unwrap_or_else(|| "Unknown".to_owned()),
            hardware_ids: string_list(&set, &dev, &HARDWARE_IDS),
            compatible_ids: string_list(&set, &dev, &COMPATIBLE_IDS),
            condition: condition(uint(&set, &dev, &NODE_STATUS), uint(&set, &dev, &PROBLEM_CODE)),
            driver,
            inf_name: string(&set, &dev, &DRIVER_INF_PATH),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_dates() {
        // 2006-06-21, the date on many inbox drivers.
        assert_eq!(date_from_filetime(127_953_216_000_000_000).as_deref(), Some("2006-06-21"));
        assert_eq!(date_from_filetime(0), None);
    }

    #[test]
    fn conditions() {
        assert_eq!(condition(Some(DN_STARTED), Some(0)), RawCondition::Working);
        assert_eq!(condition(Some(DN_HAS_PROBLEM), Some(22)), RawCondition::Problem(22));
        assert_eq!(condition(Some(0), None), RawCondition::NotStarted);
        // A stale problem code without the flag isn't a problem.
        assert_eq!(condition(Some(DN_STARTED), Some(22)), RawCondition::Working);
    }

    #[test]
    fn lists_this_machines_devices() {
        let devices = present_devices().unwrap();
        assert!(devices.len() > 10, "{}", devices.len());
        assert!(devices.iter().any(|d| d.condition == RawCondition::Working));
        assert!(devices.iter().all(|d| !d.instance_id.is_empty() && !d.class_name.is_empty()));
    }
}
