//! The elevated helper's protocol (spec §6.3). The app sends one action ID plus typed JSON
//! parameters; the helper validates both against this allowlist, does the work and writes
//! JSON-line events. No free-form commands exist in this protocol (H2, H3).

use serde::{Deserialize, Serialize};

/// Services a repair may start or restart: the ones the feature graphs depend on, none of
/// them critical to keeping Windows running.
pub const RESTARTABLE_SERVICES: [&str; 6] =
    ["WlanSvc", "bthserv", "icssvc", "Audiosrv", "AudioEndpointBuilder", "FrameServer"];

/// `StartupApproved` subkeys a startup entry can live under.
pub const STARTUP_SUBKEYS: [&str; 3] = ["Run", "Run32", "StartupFolder"];

/// Startup entries FixPoint never switches off: they belong to Windows security, and turning
/// them off would weaken it (H6).
pub const PROTECTED_STARTUP: [&str; 2] = ["SecurityHealth", "WindowsDefender"];

/// Whether a startup entry (its value or file name) is one FixPoint must leave on.
pub fn startup_is_protected(value: &str) -> bool {
    PROTECTED_STARTUP.iter().any(|p| value.trim().eq_ignore_ascii_case(p))
}

/// Every action the helper can perform. Anything else fails to parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
pub enum HelperRequest {
    RestartService { name: String },
    /// `instance` is the OS device instance ID; it never leaves the machine.
    EnableDevice { instance: String },
    CreateRestorePoint { description: String },
    /// Disk Cleanup with FixPoint's fixed preset of cache categories on one drive.
    Cleanup { drive: String },
    /// Flush the DNS cache and renew network addresses (`ipconfig`).
    NetworkQuickFix,
    /// Check the component store, repair it (DISM RestoreHealth), run System File Checker,
    /// then check again. One elevation for the whole sequence; the checks are reported as
    /// [`HelperEvent::Health`] so the app can compare before and after.
    SystemFiles,
    /// Switch a startup entry on or off in `StartupApproved`, the way Task Manager does.
    /// `machine` entries (all users, `HKLM`) need elevation; the others run unelevated.
    SetStartup { sub: String, value: String, enabled: bool, machine: bool },
    /// Download one Windows Update driver (by update ID) into a new protected staging folder
    /// and run the package checks against the device (M7). Nothing is installed.
    DownloadDriver { update_id: String, instance: String },
    /// Check a staged package again and install it with the OS driver installer. `inf` and
    /// `version` must match what was verified.
    InstallDriver { staging: String, instance: String, inf: String, version: String },
    /// Remove a driver package FixPoint added (`oemNN.inf`), so Windows goes back to the
    /// previous driver: the undo for an update.
    RemoveDriver { inf: String },
}

impl HelperRequest {
    pub fn action_id(&self) -> &'static str {
        match self {
            Self::RestartService { .. } => "restart-service",
            Self::EnableDevice { .. } => "enable-device",
            Self::CreateRestorePoint { .. } => "create-restore-point",
            Self::Cleanup { .. } => "cleanup",
            Self::NetworkQuickFix => "network-quick-fix",
            Self::SystemFiles => "system-files",
            Self::SetStartup { .. } => "set-startup",
            Self::DownloadDriver { .. } => "download-driver",
            Self::InstallDriver { .. } => "install-driver",
            Self::RemoveDriver { .. } => "remove-driver",
        }
    }

    /// The JSON parameters, without the action ID (the second command-line argument).
    pub fn params_json(&self) -> String {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        if let Some(map) = v.as_object_mut() {
            map.remove("action");
        }
        v.to_string()
    }

    /// Parses the two command-line arguments and validates the parameters.
    pub fn from_args(action: &str, params: &str) -> Result<Self, String> {
        let mut v: serde_json::Value = serde_json::from_str(params).map_err(|e| format!("parameters aren't JSON: {e}"))?;
        let map = v.as_object_mut().ok_or("parameters must be a JSON object")?;
        if map.contains_key("action") {
            return Err("parameters can't name an action".into());
        }
        map.insert("action".into(), serde_json::Value::String(action.to_owned()));
        let req: Self = serde_json::from_value(v).map_err(|e| format!("not an allowed action: {e}"))?;
        req.validate()?;
        Ok(req)
    }

    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::RestartService { name } if RESTARTABLE_SERVICES.contains(&name.as_str()) => Ok(()),
            Self::RestartService { name } => Err(format!("{name} isn't a service FixPoint may restart")),
            Self::EnableDevice { instance } => instance_id(instance),
            Self::CreateRestorePoint { description } => plain_text(description, 64),
            Self::Cleanup { drive } => {
                let b = drive.as_bytes();
                if b.len() == 2 && b[0].is_ascii_uppercase() && b[1] == b':' {
                    Ok(())
                } else {
                    Err(format!("{drive} isn't a drive letter like C:"))
                }
            }
            Self::NetworkQuickFix | Self::SystemFiles => Ok(()),
            Self::SetStartup { sub, value, enabled, .. } => {
                if !enabled && startup_is_protected(value) {
                    return Err(format!("{value} is part of Windows security and stays on"));
                }
                if !STARTUP_SUBKEYS.contains(&sub.as_str()) {
                    return Err(format!("{sub} isn't a startup location"));
                }
                if sub == "StartupFolder" && (value.contains(['\\', '/']) || value.contains("..")) {
                    return Err("a Startup-folder entry is a file name, not a path".into());
                }
                plain_text(value, 260)
            }
            Self::DownloadDriver { update_id, instance } => {
                update_guid(update_id)?;
                instance_id(instance)
            }
            Self::InstallDriver { staging, instance, inf, version } => {
                staging_name(staging)?;
                instance_id(instance)?;
                inf_file_name(inf)?;
                driver_version(version)
            }
            Self::RemoveDriver { inf } => published_inf(inf),
        }
    }
}

/// Staging folders are `FixPoint-` plus 16 lowercase hex digits; the helper builds the full
/// path itself under the Windows temp folder.
pub const STAGING_PREFIX: &str = "FixPoint-";

fn staging_name(s: &str) -> Result<(), String> {
    let ok = s
        .strip_prefix(STAGING_PREFIX)
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    ok.then_some(()).ok_or_else(|| "not a FixPoint staging folder name".into())
}

/// A Windows Update ID: a GUID, `8-4-4-4-12` hex digits.
fn update_guid(s: &str) -> Result<(), String> {
    let parts: Vec<&str> = s.split('-').collect();
    let lens = [8, 4, 4, 4, 12];
    let ok = parts.len() == 5
        && parts.iter().zip(lens).all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()));
    ok.then_some(()).ok_or_else(|| "not a Windows Update ID".into())
}

/// A file name inside a package: no path, no `..`, ends in `.inf`.
fn inf_file_name(s: &str) -> Result<(), String> {
    let ok_char = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    let ok = s.len() <= 80 && s.to_ascii_lowercase().ends_with(".inf") && !s.contains("..") && s.chars().all(ok_char);
    ok.then_some(()).ok_or_else(|| "not an INF file name".into())
}

/// A driver package Windows published into its store: `oem` + digits + `.inf`.
pub fn is_published_inf(s: &str) -> bool {
    s.to_ascii_lowercase()
        .strip_prefix("oem")
        .and_then(|r| r.strip_suffix(".inf"))
        .is_some_and(|n| (1..=5).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

fn published_inf(s: &str) -> Result<(), String> {
    is_published_inf(s)
        .then_some(())
        .ok_or_else(|| "only driver packages added after Windows was installed (oemNN.inf) can be removed".into())
}

/// `a.b.c.d`, one to four numbers.
fn driver_version(s: &str) -> Result<(), String> {
    let parts: Vec<&str> = s.split('.').collect();
    let ok = (1..=4).contains(&parts.len())
        && parts.iter().all(|p| (1..=10).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()));
    ok.then_some(()).ok_or_else(|| "not a driver version".into())
}

/// The 12-byte `StartupApproved` value: `02` on, `03` off plus the time it was switched off
/// (a FILETIME), which is what Task Manager writes.
pub fn startup_approved(enabled: bool, filetime: u64) -> [u8; 12] {
    let mut v = [0u8; 12];
    if enabled {
        v[0] = 0x02;
    } else {
        v[0] = 0x03;
        v[4..].copy_from_slice(&filetime.to_le_bytes());
    }
    v
}

/// Whether a `StartupApproved` value means "on". Task Manager treats an even first byte as
/// on (02, 06) and an odd one as off (03, 07); a missing value is on.
pub fn startup_is_on(value: Option<&[u8]>) -> bool {
    value.and_then(|v| v.first()).is_none_or(|b| b & 1 == 0)
}

fn plain_text(s: &str, max: usize) -> Result<(), String> {
    if s.is_empty() || s.chars().count() > max || s.chars().any(char::is_control) {
        return Err(format!("text must be 1–{max} printable characters"));
    }
    Ok(())
}

/// Device instance IDs: bus\\ids\\instance, from a small character set, no `..`.
fn instance_id(s: &str) -> Result<(), String> {
    let ok_char = |c: char| c.is_ascii_alphanumeric() || "\\_&.{}#-".contains(c);
    if s.is_empty() || s.len() > 200 || !s.contains('\\') || s.contains("..") || !s.chars().all(ok_char) {
        return Err("not a device instance ID".into());
    }
    Ok(())
}

/// What the helper writes, one JSON object per line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum HelperEvent {
    Started { action: String },
    /// The action moved on to one of the plan's steps (same IDs as the plan).
    Step { step: String },
    /// `percent` only when the tool reports one.
    Progress { percent: Option<f32>, text: String },
    Line { text: String },
    /// A health check's verdict. `stage` is `before` or `after`; `healthy` is `None` when
    /// the check couldn't decide.
    Health { stage: String, healthy: Option<bool>, text: String },
    Done { ok: bool, detail: String, restart: bool },
    Rejected { reason: String },
    /// Download progress in bytes; `total` only when the source says how big it is.
    Bytes { done: f64, total: Option<f64> },
    /// One trust-gate check on a downloaded package (`check` is a [`crate::TrustCheck`] slug).
    /// `passed` is `None` for a check that couldn't run (an earlier one failed).
    Gate { check: String, passed: Option<bool>, detail: String },
    /// The package passed every check and waits in `staging` to be installed.
    Staged { staging: String, inf: String, version: String, date: String, signer: String, files: u32 },
    /// Windows added the package to its driver store under this name (`oemNN.inf`).
    Published { inf: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_allowlisted_actions_only() {
        let r = HelperRequest::from_args("restart-service", r#"{"name":"WlanSvc"}"#).unwrap();
        assert_eq!(r, HelperRequest::RestartService { name: "WlanSvc".into() });
        assert_eq!(HelperRequest::from_args("system-files", "{}").unwrap(), HelperRequest::SystemFiles);
        let rejected = [
            ("restart-service", r#"{"name":"WinDefend"}"#),
            ("restart-service", r#"{"name":"WlanSvc","extra":1}"#),
            ("cmd", r#"{"line":"del /s c:\\"}"#),
            ("system-files", r#"{"action":"cleanup"}"#),
            ("sfc", "{}"),
            ("enable-device", r#"{"instance":"..\\..\\x"}"#),
            ("enable-device", r#"{"instance":"PCI\\VEN_1 & calc"}"#),
            ("cleanup", r#"{"drive":"C:\\Users"}"#),
            ("set-startup", r#"{"sub":"RunOnce","value":"x","enabled":false,"machine":false}"#),
            ("create-restore-point", r#"{"description":"line\nbreak"}"#),
            ("set-startup", r#"{"sub":"StartupFolder","value":"..\\x.lnk","enabled":false,"machine":false}"#),
            ("system-files", "not json"),
        ];
        for (action, params) in rejected {
            assert!(HelperRequest::from_args(action, params).is_err(), "{action} {params}");
        }
    }

    #[test]
    fn startup_values() {
        assert_eq!(startup_approved(true, 99), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let off = startup_approved(false, 0x0102);
        assert_eq!(off[0], 3);
        assert_eq!(&off[4..6], &[2, 1]);
        assert!(!startup_is_on(Some(&off[..])));
        assert!(startup_is_on(Some(&[6u8, 0][..])));
        assert!(startup_is_on(None));
    }

    #[test]
    fn driver_actions_take_only_well_formed_names() {
        let guid = "fac1fb01-e980-48a1-9e36-53f80abed5fc";
        let ok = [
            HelperRequest::DownloadDriver { update_id: guid.into(), instance: r"PCI\VEN_8086&DEV_9DF0\3&11583659&0&A3".into() },
            HelperRequest::InstallDriver {
                staging: "FixPoint-0123456789abcdef".into(),
                instance: r"SWC\VID_056A&PID_F004\1".into(),
                inf: "wacom_svc.inf".into(),
                version: "7.6.1.55".into(),
            },
            HelperRequest::RemoveDriver { inf: "oem42.inf".into() },
        ];
        for r in ok {
            assert_eq!(HelperRequest::from_args(r.action_id(), &r.params_json()), Ok(r));
        }
        let bad = [
            HelperRequest::DownloadDriver { update_id: "not-a-guid".into(), instance: r"PCI\X\1".into() },
            HelperRequest::InstallDriver {
                staging: r"..\..\Windows".into(),
                instance: r"PCI\X\1".into(),
                inf: "a.inf".into(),
                version: "1.0".into(),
            },
            HelperRequest::InstallDriver {
                staging: "FixPoint-0123456789abcdef".into(),
                instance: r"PCI\X\1".into(),
                inf: r"C:\evil\a.inf".into(),
                version: "1.0".into(),
            },
            HelperRequest::InstallDriver {
                staging: "FixPoint-0123456789abcdef".into(),
                instance: r"PCI\X\1".into(),
                inf: "a.inf".into(),
                version: "1.0 & del".into(),
            },
            HelperRequest::RemoveDriver { inf: "netkdnic.inf".into() },
            HelperRequest::RemoveDriver { inf: "oem1.inf.exe".into() },
            HelperRequest::InstallDriver {
                staging: "FixPoint-XYZ".into(),
                instance: r"PCI\X\1".into(),
                inf: "a.inf".into(),
                version: "1.0".into(),
            },
        ];
        for r in bad {
            assert!(r.validate().is_err(), "{r:?}");
        }
    }

    #[test]
    fn windows_security_startup_entries_are_never_switched_off() {
        for value in ["SecurityHealth", "securityhealth", "WindowsDefender"] {
            let off = HelperRequest::SetStartup { sub: "Run".into(), value: value.into(), enabled: false, machine: true };
            assert!(off.validate().is_err(), "{value}");
            let on = HelperRequest::SetStartup { sub: "Run".into(), value: value.into(), enabled: true, machine: true };
            assert!(on.validate().is_ok(), "{value}");
        }
    }

    #[test]
    fn params_round_trip_without_the_action() {
        let r = HelperRequest::SetStartup { sub: "Run".into(), value: "Contoso".into(), enabled: false, machine: true };
        let params = r.params_json();
        assert!(!params.contains("action"));
        assert_eq!(HelperRequest::from_args(r.action_id(), &params).unwrap(), r);
        let device = HelperRequest::EnableDevice { instance: r"ROOT\KDNIC\0000".into() };
        assert_eq!(HelperRequest::from_args("enable-device", &device.params_json()).unwrap(), device);
    }
}
