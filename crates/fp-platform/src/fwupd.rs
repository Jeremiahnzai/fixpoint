//! Firmware updates from fwupd (Linux, spec §9: "Partial (fwupd firmware; distro tools
//! advisory)"). FixPoint asks the local fwupd service which updates it already knows of, with
//! `fwupdmgr get-updates --json`. It never refreshes the list, downloads or installs: the user
//! installs with their software app or `fwupdmgr update` (H2, H4, H6).

use fp_model::FirmwareUpdate;
#[cfg(any(target_os = "linux", test))]
use serde_json::Value;

/// Somewhere to ask for firmware updates. Tests use a scripted one.
pub trait FirmwareSource: Send + Sync {
    /// `Err` with the reason when it can't be asked on this PC (H8).
    fn available(&self) -> Result<(), String>;
    /// The updates it lists now. Read-only.
    fn updates(&self) -> Result<Vec<FirmwareUpdate>, String>;
}

/// The firmware source for this OS: fwupd on Linux, none elsewhere (Windows gets firmware
/// through Windows Update's driver search; macOS through Software Update).
pub fn native_firmware() -> Option<Box<dyn FirmwareSource>> {
    #[cfg(target_os = "linux")]
    {
        Some(Box::new(linux::Fwupd))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// `YYYY-MM-DD` for a Unix time in seconds (UTC), without a date library.
#[cfg(any(target_os = "linux", test))]
fn date(secs: u64) -> String {
    // Howard Hinnant's days-to-civil algorithm.
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(any(target_os = "linux", test))]
fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

#[cfg(any(target_os = "linux", test))]
fn has_flag(v: &Value, flag: &str) -> bool {
    v.get("Flags").and_then(Value::as_array).is_some_and(|f| f.iter().any(|x| x.as_str() == Some(flag)))
}

/// Parses `fwupdmgr get-updates --json`: one entry per device, with the newest upgrade
/// fwupd offers for it (fwupd lists releases newest first).
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_updates(json: &str) -> Result<Vec<FirmwareUpdate>, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("fwupd's answer couldn't be read: {e}"))?;
    let devices = v.get("Devices").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for d in &devices {
        let releases = d.get("Releases").and_then(Value::as_array).cloned().unwrap_or_default();
        let flagged = releases.iter().any(|r| r.get("Flags").is_some());
        // Older fwupd versions don't flag releases; then the first one is the upgrade.
        let Some(r) = releases.iter().find(|r| !flagged || has_flag(r, "is-upgrade")) else { continue };
        let Some(version) = text(r, "Version") else { continue };
        out.push(FirmwareUpdate {
            device: text(d, "Name").unwrap_or_else(|| "Device".into()),
            vendor: text(d, "Vendor").or_else(|| text(r, "Vendor")),
            installed_version: text(d, "Version"),
            version,
            summary: text(r, "Summary"),
            urgency: text(r, "Urgency"),
            release_date: r.get("Created").and_then(Value::as_u64).filter(|s| *s > 0).map(date),
            remote: text(r, "RemoteId"),
            needs_restart: has_flag(d, "needs-reboot") || has_flag(d, "needs-shutdown"),
        });
    }
    Ok(out)
}

#[cfg(target_os = "linux")]
mod linux {
    use std::time::Duration;

    use fp_model::FirmwareUpdate;

    use super::{parse_updates, FirmwareSource};
    use crate::exec::{self, Tool};

    /// fwupd may start its service and enumerate devices on the first call.
    const LIMIT: Duration = Duration::from_secs(60);
    /// fwupdmgr's exit code for "nothing to do": no updates, or no updatable devices.
    const NOTHING_TO_DO: i32 = 2;

    pub(super) struct Fwupd;

    impl FirmwareSource for Fwupd {
        fn available(&self) -> Result<(), String> {
            if ["/usr/bin/fwupdmgr", "/bin/fwupdmgr"].iter().any(|p| std::path::Path::new(p).is_file()) {
                Ok(())
            } else {
                Err("Firmware updates need fwupd (package fwupd), which isn't installed.".into())
            }
        }

        fn updates(&self) -> Result<Vec<FirmwareUpdate>, String> {
            // Never prompts: no upload-report question, no "refresh now?" question.
            let args = ["get-updates", "--json", "--no-unreported-check", "--no-metadata-check"];
            let ran = exec::run_full(Tool::Fwupdmgr, &args, LIMIT)?;
            match ran.code {
                Some(0) => parse_updates(&ran.stdout),
                Some(NOTHING_TO_DO) if !ran.stdout.trim_start().starts_with('{') => Ok(Vec::new()),
                Some(NOTHING_TO_DO) => parse_updates(&ran.stdout),
                code => {
                    let said = ran.stderr.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_owned();
                    let code = code.map_or_else(|| "a signal".to_owned(), |c| format!("exit status {c}"));
                    Err(if said.is_empty() {
                        format!("fwupd couldn't list firmware updates (fwupdmgr {code}). Is the fwupd service running?")
                    } else {
                        format!("fwupd couldn't list firmware updates: {said}")
                    })
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Runs on the CI runner: an answer, or a reason.
        #[test]
        fn asks_this_machine() {
            let f = Fwupd;
            if f.available().is_ok() {
                match f.updates() {
                    Ok(_) => {}
                    Err(e) => assert!(!e.is_empty()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{
      "Devices": [
        {
          "Name": "Thunderbolt host controller",
          "Vendor": "Lenovo",
          "Version": "20.00",
          "Flags": ["internal", "updatable", "require-ac", "needs-reboot"],
          "Releases": [
            {"Version": "21.00", "Summary": "Lenovo ThinkPad Thunderbolt Firmware", "Urgency": "high",
             "Created": 1700000000, "RemoteId": "lvfs", "Flags": ["is-upgrade", "trusted-metadata"]},
            {"Version": "19.00", "RemoteId": "lvfs", "Flags": ["is-downgrade"]}
          ]
        },
        {
          "Name": "UEFI dbx",
          "Version": "217",
          "Releases": [{"Version": "220", "RemoteId": "lvfs", "Flags": ["is-downgrade"]}]
        },
        {
          "Name": "Unifying Receiver",
          "Vendor": "Logitech",
          "Version": "RQR12.07",
          "Releases": [{"Version": "RQR12.11", "Created": 1580000000}]
        },
        {"Name": "No releases", "Version": "1.0"}
      ]
    }"#;

    #[test]
    fn lists_the_upgrade_per_device() {
        let u = parse_updates(ANSWER).unwrap();
        assert_eq!(u.len(), 2, "{u:?}");
        let t = &u[0];
        assert_eq!(t.device, "Thunderbolt host controller");
        assert_eq!((t.installed_version.as_deref(), t.version.as_str()), (Some("20.00"), "21.00"));
        assert_eq!(t.urgency.as_deref(), Some("high"));
        assert_eq!(t.remote.as_deref(), Some("lvfs"));
        assert_eq!(t.release_date.as_deref(), Some("2023-11-14"));
        assert!(t.needs_restart);
        // An old fwupd that doesn't flag releases: the first is the upgrade.
        assert_eq!(u[1].version, "RQR12.11");
        assert_eq!(u[1].release_date.as_deref(), Some("2020-01-26"));
        assert!(!u[1].needs_restart);
    }

    #[test]
    fn empty_and_broken_answers() {
        assert!(parse_updates(r#"{"Devices": []}"#).unwrap().is_empty());
        assert!(parse_updates("{}").unwrap().is_empty());
        assert!(parse_updates("No updates").is_err());
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(951_782_400), "2000-02-29");
        assert_eq!(date(1_700_000_000), "2023-11-14");
    }
}
