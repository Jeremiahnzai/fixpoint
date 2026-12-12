//! The target device's IDs and installed driver, read by whoever runs the checks (the
//! helper reads them itself rather than trusting the app's copy).

use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_CompatibleIds, DEVPKEY_Device_DriverDate, DEVPKEY_Device_DriverInfPath, DEVPKEY_Device_DriverVersion,
    DEVPKEY_Device_HardwareIds, DEVPROPTYPE,
};
use windows::Win32::Foundation::DEVPROPKEY;

use super::wide;
use crate::gate::DeviceFacts;
use crate::version::iso_from_filetime;

const TYPE_FILETIME: u32 = 0x10;
const TYPE_STRING: u32 = 0x12;
const TYPE_STRING_LIST: u32 = 0x2012;

/// What the checks and the undo need about one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub facts: DeviceFacts,
    /// The installed driver's INF in the driver store (`oem12.inf`).
    pub inf: Option<String>,
}

fn property(dev: u32, key: &DEVPROPKEY) -> Option<(u32, Vec<u8>)> {
    let mut ty = DEVPROPTYPE(0);
    let mut size = 0u32;
    // SAFETY: a size query with no buffer, as the API documents.
    let r = unsafe { CM_Get_DevNode_PropertyW(dev, key, &mut ty, None, &mut size, 0) };
    if r != CR_BUFFER_SMALL || size == 0 || size > 64 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` holds exactly `size` bytes.
    let r = unsafe { CM_Get_DevNode_PropertyW(dev, key, &mut ty, Some(buf.as_mut_ptr()), &mut size, 0) };
    (r == CR_SUCCESS).then(|| {
        buf.truncate(size as usize);
        (ty.0, buf)
    })
}

fn utf16(bytes: &[u8]) -> String {
    let u: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&u)
}

fn string(dev: u32, key: &DEVPROPKEY) -> Option<String> {
    match property(dev, key)? {
        (TYPE_STRING, b) => Some(utf16(&b).trim_end_matches('\0').to_owned()).filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn list(dev: u32, key: &DEVPROPKEY) -> Vec<String> {
    match property(dev, key) {
        Some((TYPE_STRING_LIST, b)) => utf16(&b).split('\0').filter(|s| !s.is_empty()).map(str::to_owned).collect(),
        _ => Vec::new(),
    }
}

fn date(dev: u32, key: &DEVPROPKEY) -> Option<String> {
    match property(dev, key)? {
        (TYPE_FILETIME, b) if b.len() >= 8 => iso_from_filetime(u64::from_le_bytes(b[..8].try_into().ok()?)),
        _ => None,
    }
}

/// Reads a present device by its instance ID.
pub fn read(instance: &str) -> Result<Node, String> {
    let id = wide(instance);
    let mut dev = 0u32;
    // SAFETY: `id` is NUL-terminated and outlives the call; `dev` is a valid out-parameter.
    let r = unsafe { CM_Locate_DevNodeW(&mut dev, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    if r != CR_SUCCESS {
        return Err("The device isn't connected any more".into());
    }
    let mut ids = list(dev, &DEVPKEY_Device_HardwareIds);
    ids.extend(list(dev, &DEVPKEY_Device_CompatibleIds));
    Ok(Node {
        facts: DeviceFacts {
            ids,
            version: string(dev, &DEVPKEY_Device_DriverVersion),
            date: date(dev, &DEVPKEY_Device_DriverDate),
        },
        inf: string(dev, &DEVPKEY_Device_DriverInfPath),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_device_is_an_error() {
        assert!(super::read(r"ROOT\FIXPOINT_NO_SUCH_DEVICE\0000").is_err());
    }
}
