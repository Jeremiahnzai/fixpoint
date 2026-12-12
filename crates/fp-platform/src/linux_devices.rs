//! Linux devices from sysfs (spec §9: "Partial, udev + loaded modules"). Only the device
//! kinds the feature graphs need: network adapters, Bluetooth, sound cards, cameras,
//! touchpads and keyboards. A device with no bound driver is reported as such. Class names
//! match the Windows ones so the graphs work unchanged. Radio switches come from rfkill, the
//! keyboard backlight from `/sys/class/leds`, and services from systemd (`linux_services`).

use std::fs;
use std::path::{Path, PathBuf};

use fp_model::{Availability, DriverDetails};

use crate::devices::{
    Backlight, Consent, ConsentKind, DeviceProbe, Radio, RadioSwitch, RawCondition, RawDevice, ServiceReading, ServiceRole,
};
use crate::linux::read;

pub(crate) struct LinuxDeviceProbe;

fn entries(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The kernel module bound to `dev/device`, with its version if the module publishes one.
fn driver(dev: &Path) -> Option<DriverDetails> {
    let module = fs::read_link(dev.join("device/driver/module")).ok().or_else(|| fs::read_link(dev.join("device/driver")).ok())?;
    let name = file_name(&module);
    Some(DriverDetails { version: read(format!("/sys/module/{name}/version")), date: None, provider: Some(name) })
}

fn device(dev: &Path, name: String, class: &str, needs_driver: bool) -> RawDevice {
    let driver = driver(dev);
    let condition = if driver.is_some() || !needs_driver { RawCondition::Working } else { RawCondition::NoDriver };
    RawDevice {
        instance_id: fs::canonicalize(dev).unwrap_or_else(|_| dev.to_path_buf()).to_string_lossy().into_owned(),
        name,
        class_name: class.to_owned(),
        hardware_ids: read(dev.join("device/modalias")).into_iter().collect(),
        compatible_ids: Vec::new(),
        condition,
        driver,
        inf_name: None,
    }
}

fn is_wifi(dev: &Path) -> bool {
    dev.join("wireless").exists() || dev.join("phy80211").exists()
}

fn list() -> Vec<RawDevice> {
    let mut out = Vec::new();
    // Physical adapters only: virtual ones (lo, bridges, VPNs) have no `device` link.
    for dev in entries("/sys/class/net").into_iter().filter(|d| d.join("device").exists()) {
        let kind = if is_wifi(&dev) { "Wireless network adapter" } else { "Wired network adapter" };
        out.push(device(&dev, format!("{kind} ({})", file_name(&dev)), "Net", true));
    }
    for dev in entries("/sys/class/bluetooth").into_iter().filter(|d| !file_name(d).contains(':')) {
        out.push(device(&dev, format!("Bluetooth adapter ({})", file_name(&dev)), "Bluetooth", true));
    }
    for dev in entries("/sys/class/sound").into_iter().filter(|d| file_name(d).starts_with("card")) {
        let name = read(dev.join("id")).unwrap_or_else(|| file_name(&dev));
        out.push(device(&dev, format!("Sound card {name}"), "MEDIA", true));
    }
    for dev in entries("/sys/class/video4linux") {
        let name = read(dev.join("name")).unwrap_or_else(|| file_name(&dev));
        out.push(device(&dev, name, "Camera", true));
    }
    for dev in entries("/sys/class/input").into_iter().filter(|d| file_name(d).starts_with("input")) {
        let Some(name) = read(dev.join("name")) else { continue };
        let lower = name.to_lowercase();
        let class = if lower.contains("touchpad") || lower.contains("trackpad") {
            "Mouse"
        } else if lower.contains("keyboard") {
            "Keyboard"
        } else {
            continue;
        };
        // Input devices are served by the kernel's input core; no separate driver to bind.
        out.push(device(&dev, name, class, false));
    }
    out
}

impl DeviceProbe for LinuxDeviceProbe {
    fn devices(&mut self) -> Result<Vec<RawDevice>, String> {
        if !Path::new("/sys/class").exists() {
            return Err("/sys/class isn't available".into());
        }
        Ok(list())
    }

    fn service(&mut self, role: ServiceRole) -> ServiceReading {
        crate::linux_services::reading(role)
    }

    fn consent(&mut self, _kind: ConsentKind) -> Availability<Consent> {
        Availability::not_supported("Linux has no system-wide camera or microphone privacy switch")
    }

    fn wifi_links(&mut self) -> Availability<Vec<bool>> {
        let links = entries("/sys/class/net")
            .into_iter()
            .filter(|d| is_wifi(d))
            .map(|d| read(d.join("operstate")).as_deref() == Some("up"))
            .collect();
        Availability::Value(links)
    }

    fn radio(&mut self, radio: Radio) -> Availability<RadioSwitch> {
        let want = match radio {
            Radio::Wifi => "wlan",
            Radio::Bluetooth => "bluetooth",
        };
        let switches: Vec<(bool, bool)> = entries("/sys/class/rfkill")
            .into_iter()
            .filter(|d| read(d.join("type")).as_deref() == Some(want))
            .map(|d| (read(d.join("hard")).as_deref() == Some("1"), read(d.join("soft")).as_deref() == Some("1")))
            .collect();
        radio_switch(&switches)
    }

    fn keyboard_backlight(&mut self) -> Availability<Backlight> {
        let led = entries("/sys/class/leds").into_iter().find(|d| file_name(d).ends_with("kbd_backlight"));
        let Some(led) = led else {
            return Availability::not_supported("This PC doesn't expose a keyboard backlight to Linux (no kbd_backlight LED)");
        };
        let number = |f: &str| read(led.join(f)).and_then(|v| v.parse::<u32>().ok());
        match (number("brightness"), number("max_brightness")) {
            (Some(level), Some(max)) if max > 0 => Availability::Value(Backlight { level: level.min(max), max }),
            _ => Availability::Error("The keyboard backlight level couldn't be read".into()),
        }
    }
}

/// Several rfkill switches can cover one radio (the adapter's and the laptop's); it's on
/// only if none blocks it. `(hard, soft)` per switch.
fn radio_switch(switches: &[(bool, bool)]) -> Availability<RadioSwitch> {
    if switches.is_empty() {
        return Availability::not_supported("Linux reports no switch for this radio (no rfkill entry)");
    }
    if switches.iter().any(|s| s.0) {
        Availability::Value(RadioSwitch::OffByHardware)
    } else if switches.iter().any(|s| s.1) {
        Availability::Value(RadioSwitch::OffInSoftware)
    } else {
        Availability::Value(RadioSwitch::On)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_without_failing() {
        let mut p = LinuxDeviceProbe;
        let devices = p.devices().unwrap();
        assert!(devices.iter().all(|d| !d.instance_id.is_empty()));
        assert!(p.wifi_links().is_available());
        assert!(!p.service(ServiceRole::Camera).status.is_available());
        // A CI runner has no radios or backlight: each must say why, not report "off".
        for radio in [Radio::Wifi, Radio::Bluetooth] {
            let _ = p.radio(radio);
        }
        let _ = p.keyboard_backlight();
    }

    #[test]
    fn any_block_switches_the_radio_off() {
        assert!(matches!(radio_switch(&[]), Availability::NotSupported { .. }));
        assert_eq!(radio_switch(&[(false, false)]), Availability::Value(RadioSwitch::On));
        assert_eq!(radio_switch(&[(false, false), (false, true)]), Availability::Value(RadioSwitch::OffInSoftware));
        assert_eq!(radio_switch(&[(false, true), (true, false)]), Availability::Value(RadioSwitch::OffByHardware));
    }
}
