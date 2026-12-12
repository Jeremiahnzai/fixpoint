//! Device classification (spec §5, M5): OS problem codes → `DeviceState`, a plain-language
//! explanation and advice that matches the cause. A disabled device is a configuration
//! problem, so it gets "turn it back on", never driver advice.

use fp_model::{Advice, Availability, Device, DeviceGroup, DeviceState};
use fp_platform::{RawCondition, RawDevice};

pub struct Classified {
    pub state: DeviceState,
    pub explanation: String,
    pub advice: Advice,
}

fn c(state: DeviceState, explanation: &str, advice: Advice) -> Classified {
    Classified { state, explanation: explanation.to_owned(), advice }
}

/// Windows `CM_PROB_*` codes (the "Code N" in Device Manager) and the Linux equivalents.
pub fn classify(condition: RawCondition) -> Classified {
    use DeviceState as S;
    match condition {
        RawCondition::Working => c(S::Ok, "Working.", Advice::NoAction),
        RawCondition::NotStarted => c(
            S::UnableToVerify,
            "Present but not started. Some devices only start when they're used.",
            Advice::NoAction,
        ),
        RawCondition::NoDriver => c(S::DriverMissing, "No driver is loaded for this device.", Advice::InstallDriver),
        RawCondition::Problem(code) => match code {
            22 => c(S::Disabled, "Turned off in Device Manager.", Advice::ReEnableDevice),
            29 => c(
                S::Disabled,
                "Turned off in the PC's firmware (BIOS/UEFI) settings.",
                Advice::ChangeSetting { setting: "Firmware (BIOS/UEFI) settings".into() },
            ),
            1 | 28 => c(S::DriverMissing, "No driver is installed for this device.", Advice::InstallDriver),
            18 => c(S::DriverMissing, "Windows needs this device's driver reinstalled.", Advice::ReinstallDriver),
            3 | 10 | 19 | 31 | 37 | 39 | 40 | 48 | 52 => c(
                S::DriverError { code },
                match code {
                    10 => "The device couldn't start; its driver reported an error.",
                    48 => "The driver is blocked because it's known to cause problems.",
                    52 => "Windows can't verify the driver's digital signature.",
                    _ => "Windows couldn't load the driver, or the driver is damaged.",
                },
                Advice::ReinstallDriver,
            ),
            32 => c(
                S::DriverError { code },
                "The driver's start setting is set to disabled.",
                Advice::ChangeSetting { setting: "The driver's start setting".into() },
            ),
            24 | 43 => c(
                S::PossibleHardwareFault,
                if code == 43 {
                    "Windows stopped this device because it reported problems."
                } else {
                    "The device isn't responding, or isn't connected properly."
                },
                Advice::CheckHardware,
            ),
            14 => c(S::UnableToVerify, "Restart the PC to finish setting up this device.", Advice::NoAction),
            21 | 45 | 47 => c(S::UnableToVerify, "Not connected right now, or ready to be removed.", Advice::NoAction),
            _ => Classified {
                state: S::UnableToVerify,
                explanation: format!("Windows reports problem code {code} for this device."),
                advice: Advice::FollowGuidedCheck,
            },
        },
    }
}

pub fn group(class_name: &str) -> DeviceGroup {
    match class_name.to_ascii_lowercase().as_str() {
        "net" | "netservice" | "nettrans" | "netclient" => DeviceGroup::Network,
        "bluetooth" => DeviceGroup::Bluetooth,
        "media" | "audioendpoint" => DeviceGroup::Audio,
        "camera" | "image" => DeviceGroup::Camera,
        "display" | "monitor" => DeviceGroup::Display,
        "keyboard" | "mouse" | "hidclass" => DeviceGroup::Input,
        "diskdrive" | "hdc" | "scsiadapter" | "volume" | "storagevolume" | "cdrom" | "sdhost" => DeviceGroup::Storage,
        "usb" | "usbdevice" => DeviceGroup::Usb,
        "battery" => DeviceGroup::Power,
        "system" | "computer" | "processor" | "firmware" | "softwaredevice" | "softwarecomponent" | "securitydevices" => {
            DeviceGroup::System
        }
        _ => DeviceGroup::Other,
    }
}

fn identifies_model(token: &str) -> bool {
    let t = token.to_ascii_uppercase();
    ["VEN_", "DEV_", "VID_", "PID_"].iter().any(|p| t.starts_with(p))
}

/// Keeps the bus and the vendor/device (or VID/PID) parts of a hardware ID and masks the
/// rest, which can identify this particular unit.
pub fn mask_hardware_id(id: &str) -> String {
    let mut parts = id.splitn(3, '\\');
    let bus = parts.next().unwrap_or_default();
    let Some(first) = parts.next() else { return bus.to_owned() };
    let tokens: Vec<&str> = first.split('&').collect();
    let kept: Vec<&str> = tokens.iter().copied().filter(|t| identifies_model(t)).collect();
    let mut out = if !kept.is_empty() {
        let mut s = format!("{bus}\\{}", kept.join("&"));
        if kept.len() < tokens.len() {
            s.push_str("&…");
        }
        s
    } else if first.len() <= 24 && !first.contains('{') {
        format!("{bus}\\{first}")
    } else {
        format!("{bus}\\…")
    };
    if parts.next().is_some() {
        out.push_str("\\…");
    }
    out
}

/// An opaque key for the UI: FNV-1a of the instance ID.
pub fn key(instance_id: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in instance_id.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("d{h:016x}")
}

pub fn device(raw: &RawDevice) -> Device {
    let Classified { state, explanation, advice } = classify(raw.condition);
    Device {
        key: key(&raw.instance_id),
        name: raw.name.clone(),
        class_name: raw.class_name.clone(),
        group: group(&raw.class_name),
        state,
        problem_code: match raw.condition {
            RawCondition::Problem(code) => Some(code),
            _ => None,
        },
        explanation,
        advice,
        driver: match &raw.driver {
            Some(d) => Availability::Value(d.clone()),
            None => Availability::not_supported("No driver details are recorded for this device"),
        },
        hardware_id: match raw.hardware_ids.first() {
            Some(id) => Availability::Value(mask_hardware_id(id)),
            None => Availability::not_supported("This device has no hardware ID"),
        },
    }
}

/// Every device, grouped and then sorted by name.
pub fn devices(raw: &[RawDevice]) -> Vec<Device> {
    sorted(raw.iter().map(device).collect())
}

pub fn sorted(mut out: Vec<Device>) -> Vec<Device> {
    out.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_is_disabled_and_gets_no_driver_advice() {
        let d = classify(RawCondition::Problem(22));
        assert_eq!(d.state, DeviceState::Disabled);
        assert_eq!(d.advice, Advice::ReEnableDevice);
        assert!(!d.advice.is_driver_advice());
    }

    #[test]
    fn problem_code_table() {
        use DeviceState as S;
        let cases = [
            (RawCondition::Working, S::Ok),
            (RawCondition::NotStarted, S::UnableToVerify),
            (RawCondition::NoDriver, S::DriverMissing),
            (RawCondition::Problem(28), S::DriverMissing),
            (RawCondition::Problem(10), S::DriverError { code: 10 }),
            (RawCondition::Problem(43), S::PossibleHardwareFault),
            (RawCondition::Problem(29), S::Disabled),
            (RawCondition::Problem(999), S::UnableToVerify),
        ];
        for (cond, want) in cases {
            assert_eq!(classify(cond).state, want, "{cond:?}");
        }
    }

    #[test]
    fn configuration_problems_never_get_driver_advice() {
        // Codes whose cause is a setting, not a driver.
        for code in [22, 29, 32] {
            assert!(!classify(RawCondition::Problem(code)).advice.is_driver_advice(), "code {code}");
        }
        // Unknown codes get a guided check, not a guess.
        assert_eq!(classify(RawCondition::Problem(77)).advice, Advice::FollowGuidedCheck);
    }

    #[test]
    fn hardware_ids_are_masked() {
        assert_eq!(mask_hardware_id(r"PCI\VEN_8086&DEV_9DF0&SUBSYS_00748086&REV_30"), r"PCI\VEN_8086&DEV_9DF0&…");
        assert_eq!(mask_hardware_id(r"USB\VID_046D&PID_C52B&MI_00"), r"USB\VID_046D&PID_C52B&…");
        assert_eq!(mask_hardware_id(r"ACPI\INT33A1"), r"ACPI\INT33A1");
        assert_eq!(
            mask_hardware_id(r"SWD\MMDEVAPI\{0.0.0.00000000}.{a1b2c3d4-0000-1111-2222-333344445555}"),
            r"SWD\MMDEVAPI\…"
        );
        assert_eq!(mask_hardware_id(r"USB\VID_8087&PID_0A2B\5&2A1B3C4D&0&7"), r"USB\VID_8087&PID_0A2B\…");
    }

    #[test]
    fn keys_are_stable_and_opaque() {
        let id = r"USB\VID_8087&PID_0A2B\5&2A1B3C4D&0&7";
        assert_eq!(key(id), key(id));
        assert_ne!(key(id), key(r"USB\VID_8087&PID_0A2B\5&2A1B3C4D&0&8"));
        assert!(!key(id).contains("2A1B3C4D"));
    }

    #[test]
    fn groups() {
        assert_eq!(group("Net"), DeviceGroup::Network);
        assert_eq!(group("AudioEndpoint"), DeviceGroup::Audio);
        assert_eq!(group("WhoKnows"), DeviceGroup::Other);
    }
}
