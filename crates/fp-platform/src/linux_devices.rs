//! Linux devices from sysfs (spec §9: "Partial, udev + loaded modules"). Only the device
//! kinds the feature graphs need: network adapters, Bluetooth, sound cards, cameras,
//! touchpads and keyboards. A device with no bound driver is reported as such. Class names
//! match the Windows ones so the graphs work unchanged.

use std::fs;
use std::path::{Path, PathBuf};

use fp_model::{Availability, DriverDetails};

use crate::devices::{Consent, ConsentKind, DeviceProbe, RawCondition, RawDevice, ServiceReading, ServiceRole};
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
        let display = match role {
            ServiceRole::Wlan | ServiceRole::Hotspot => "NetworkManager",
            ServiceRole::Bluetooth => "bluetooth",
            ServiceRole::Audio | ServiceRole::AudioEndpoints => "PipeWire / PulseAudio",
            ServiceRole::Camera => "camera access",
        };
        ServiceReading {
            display: display.to_owned(),
            name: String::new(),
            status: Availability::not_supported("Service checks on Linux come in a later update"),
        }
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
        assert!(!p.service(ServiceRole::Audio).status.is_available());
    }
}
