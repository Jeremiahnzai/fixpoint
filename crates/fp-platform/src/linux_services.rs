//! systemd service state for the feature graphs (M8), read with `systemctl show` (allowlisted,
//! read-only). Each role lists the units that can provide it, most common first; the first
//! one systemd knows is reported. Audio runs as a user service (PipeWire / PulseAudio).

use std::time::Duration;

use fp_model::Availability;

use crate::devices::{RunState, ServiceReading, ServiceRole, ServiceStatus, StartType};
use crate::exec::{self, Tool};

struct Unit {
    unit: &'static str,
    display: &'static str,
    user: bool,
}

fn candidates(role: ServiceRole) -> &'static [Unit] {
    const NETWORK: &[Unit] = &[
        Unit { unit: "NetworkManager.service", display: "NetworkManager", user: false },
        Unit { unit: "iwd.service", display: "iwd (iNet wireless daemon)", user: false },
        Unit { unit: "wpa_supplicant.service", display: "wpa_supplicant", user: false },
    ];
    match role {
        ServiceRole::Wlan | ServiceRole::Hotspot => NETWORK,
        ServiceRole::Bluetooth => &[Unit { unit: "bluetooth.service", display: "BlueZ (bluetooth.service)", user: false }],
        ServiceRole::Audio => &[
            Unit { unit: "pipewire.service", display: "PipeWire", user: true },
            Unit { unit: "pulseaudio.service", display: "PulseAudio", user: true },
        ],
        ServiceRole::AudioEndpoints => &[
            Unit { unit: "wireplumber.service", display: "WirePlumber", user: true },
            Unit { unit: "pipewire-media-session.service", display: "PipeWire Media Session", user: true },
            Unit { unit: "pulseaudio.service", display: "PulseAudio", user: true },
        ],
        ServiceRole::Camera => &[],
    }
}

/// What one `systemctl show --property=LoadState,ActiveState,UnitFileState` printed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UnitState {
    NotFound,
    Found(ServiceStatus),
}

fn field<'a>(out: &'a str, key: &str) -> Option<&'a str> {
    out.lines().find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('='))).map(str::trim)
}

pub(crate) fn parse(out: &str) -> Option<UnitState> {
    let get = |key| field(out, key);
    let load = get("LoadState")?;
    if load == "not-found" {
        return Some(UnitState::NotFound);
    }
    let state = match get("ActiveState")? {
        "active" | "reloading" => RunState::Running,
        "activating" | "deactivating" => RunState::Changing,
        _ => RunState::Stopped, // inactive, failed, maintenance
    };
    let start = if load == "masked" {
        StartType::Disabled
    } else {
        match get("UnitFileState").unwrap_or("") {
            "enabled" | "enabled-runtime" | "linked" | "linked-runtime" | "alias" => StartType::Automatic,
            "static" | "indirect" | "generated" | "transient" => StartType::OnDemand,
            "masked" | "masked-runtime" => StartType::Disabled,
            // "disabled" units still start when another unit or a socket asks for them.
            "disabled" => StartType::OnDemand,
            _ => StartType::Other,
        }
    };
    Some(UnitState::Found(ServiceStatus { state, start }))
}

fn show(u: &Unit) -> Result<UnitState, String> {
    let mut args = Vec::with_capacity(4);
    if u.user {
        args.push("--user");
    }
    args.extend(["show", "--property=LoadState,ActiveState,UnitFileState", u.unit]);
    let out = exec::run(Tool::Systemctl, &args, Duration::from_secs(5))?;
    parse(&out).ok_or_else(|| format!("systemctl didn't report {}", u.unit))
}

pub(crate) fn reading(role: ServiceRole) -> ServiceReading {
    let list = candidates(role);
    if list.is_empty() {
        return ServiceReading {
            display: "camera access".into(),
            name: String::new(),
            status: Availability::not_supported("Linux has no camera service: apps open the camera directly"),
        };
    }
    let mut first_error = None;
    for u in list {
        match show(u) {
            Ok(UnitState::Found(status)) => {
                return ServiceReading { display: u.display.into(), name: u.unit.into(), status: Availability::Value(Some(status)) };
            }
            Ok(UnitState::NotFound) => {}
            Err(e) if first_error.is_none() => first_error = Some(e),
            Err(_) => {}
        }
    }
    let names: Vec<&str> = list.iter().map(|u| u.display).collect();
    let status = match first_error {
        // `systemctl --user` fails outside a desktop session (no user bus).
        Some(e) => Availability::Error(format!("The service state couldn't be read: {e}")),
        None => Availability::Value(None),
    };
    ServiceReading { display: names.join(" or "), name: list[0].unit.into(), status }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(state: RunState, start: StartType) -> Option<UnitState> {
        Some(UnitState::Found(ServiceStatus { state, start }))
    }

    #[test]
    fn parses_systemctl_show() {
        let run = "LoadState=loaded\nActiveState=active\nUnitFileState=enabled\n";
        assert_eq!(parse(run), found(RunState::Running, StartType::Automatic));
        let off = "ActiveState=inactive\nUnitFileState=disabled\nLoadState=loaded\n";
        assert_eq!(parse(off), found(RunState::Stopped, StartType::OnDemand));
        let masked = "LoadState=masked\nActiveState=inactive\nUnitFileState=masked\n";
        assert_eq!(parse(masked), found(RunState::Stopped, StartType::Disabled));
        let failed = "LoadState=loaded\nActiveState=failed\nUnitFileState=static\n";
        assert_eq!(parse(failed), found(RunState::Stopped, StartType::OnDemand));
        let starting = "LoadState=loaded\nActiveState=activating\nUnitFileState=enabled\n";
        assert_eq!(parse(starting), found(RunState::Changing, StartType::Automatic));
        assert_eq!(parse("LoadState=not-found\nActiveState=inactive\nUnitFileState=\n"), Some(UnitState::NotFound));
        assert_eq!(parse(""), None);
    }

    #[test]
    fn camera_says_why() {
        assert!(matches!(reading(ServiceRole::Camera).status, Availability::NotSupported { .. }));
    }

    /// On the CI runner (no desktop session) system units answer; user units may not.
    #[test]
    fn reads_without_failing() {
        for role in ServiceRole::ALL {
            let r = reading(role);
            assert!(!r.display.is_empty(), "{role:?}");
        }
    }
}
