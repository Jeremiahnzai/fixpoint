//! When apps were last opened, from what Windows already records:
//!
//! - **UserAssist** (`HKCU`, no admin needed): Explorer's launch history for the Start menu,
//!   taskbar and desktop. Value names are ROT13-encoded program paths (with known-folder
//!   IDs), app IDs or shortcut names; the data holds a run count and the last run time.
//! - **Prefetch** (`C:\Windows\Prefetch`): readable only by administrators. FixPoint never
//!   runs elevated, so this source normally reports "permission required" and is never
//!   used as a reason to ask for elevation.
//!
//! Nothing here reads file last-access times, which Windows often doesn't update.

use std::path::Path;

use fp_model::Availability;

use super::known;
use super::registry::{self, HKEY_CURRENT_USER, VIEW_64};
use crate::cleanup::{LaunchRecord, LaunchTarget};

const USER_ASSIST: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist";
/// Programs, and shortcuts.
const GUIDS: [&str; 2] = ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"];
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
/// Seconds between 1601-01-01 (FILETIME) and 1970-01-01.
const EPOCH_DIFF_S: f64 = 11_644_473_600.0;

pub(crate) fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => char::from((c as u8 - b'a' + 13) % 26 + b'a'),
            'A'..='Z' => char::from((c as u8 - b'A' + 13) % 26 + b'A'),
            _ => c,
        })
        .collect()
}

fn filetime_unix(ft: u64) -> Option<f64> {
    let s = ft as f64 / 1e7 - EPOCH_DIFF_S;
    (ft != 0 && s > 0.0).then_some(s)
}

/// One UserAssist value (Windows 7 and later: 72 bytes; count at 4, last run at 60).
/// `expand` turns `{known-folder}\rest` into a full path.
pub(crate) fn parse_record(encoded: &str, data: &[u8], expand: impl Fn(&str) -> Option<String>) -> Option<LaunchRecord> {
    let name = rot13(encoded);
    if name.starts_with("UEME_") || data.len() < 68 {
        return None;
    }
    let count = u32::from_le_bytes(data[4..8].try_into().ok()?);
    let last = filetime_unix(u64::from_le_bytes(data[60..68].try_into().ok()?))?;
    let lower = name.to_lowercase();
    let target = if let Some(stem) = lower.strip_suffix(".lnk") {
        LaunchTarget::Shortcut(stem.rsplit('\\').next().unwrap_or(stem).to_owned())
    } else if lower.contains('\\') {
        LaunchTarget::Path(expand(&name)?.to_lowercase())
    } else {
        LaunchTarget::AppId(lower)
    };
    Some(LaunchRecord { target, last_unix_s: last, count: (count > 0).then_some(count) })
}

/// Windows' launch history for this user.
pub(crate) fn launch_history() -> Availability<Vec<LaunchRecord>> {
    let tracking_off = registry::entry(HKEY_CURRENT_USER, ADVANCED, VIEW_64)
        .ok()
        .flatten()
        .and_then(|e| e.dword("Start_TrackProgs"))
        == Some(0);
    if tracking_off {
        return Availability::not_supported(
            "Windows is set not to track app launches (Settings › Privacy & security › General)",
        );
    }
    let mut out = Vec::new();
    for guid in GUIDS {
        match registry::values_with(HKEY_CURRENT_USER, &format!(r"{USER_ASSIST}\{guid}\Count"), 72) {
            Ok(values) => out.extend(values.iter().filter_map(|(n, d)| parse_record(n, d, known::expand))),
            Err(registry::RegError::AccessDenied) => return Availability::PermissionRequired,
            Err(e) => return Availability::Error(format!("Windows' launch history couldn't be read ({e:?})")),
        }
    }
    Availability::Value(out)
}

/// `CONTOSO.EXE-1A2B3C4D.pf` → `contoso.exe`.
pub(crate) fn prefetch_exe(file: &str) -> Option<String> {
    let stem = file.strip_suffix(".pf").or_else(|| file.strip_suffix(".PF"))?;
    let (exe, hash) = stem.rsplit_once('-')?;
    (hash.len() == 8 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !exe.is_empty()).then(|| exe.to_lowercase())
}

/// Last run per program from Prefetch, when this process may read it.
pub(crate) fn prefetch(windows: &Path) -> Availability<Vec<(String, f64)>> {
    match std::fs::read_dir(windows.join("Prefetch")) {
        Ok(entries) => Availability::Value(
            entries
                .flatten()
                .filter_map(|e| {
                    let exe = prefetch_exe(&e.file_name().to_string_lossy())?;
                    let t = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
                    Some((exe, t.as_secs_f64()))
                })
                .collect(),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Availability::PermissionRequired,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Availability::not_supported("Prefetch is turned off on this PC"),
        Err(e) => Availability::Error(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(count: u32, filetime: u64) -> Vec<u8> {
        let mut d = vec![0u8; 72];
        d[4..8].copy_from_slice(&count.to_le_bytes());
        d[60..68].copy_from_slice(&filetime.to_le_bytes());
        d
    }

    /// 2026-01-01T00:00:00Z as a FILETIME.
    const NEW_YEAR: u64 = (1_767_225_600 + 11_644_473_600) * 10_000_000;

    #[test]
    fn rot13_round_trips() {
        assert_eq!(rot13("Zvpebfbsg.Jvaqbjf.Rkcybere"), "Microsoft.Windows.Explorer");
        assert_eq!(rot13(&rot13("C:\\Tools\\x.exe {GUID}")), "C:\\Tools\\x.exe {GUID}");
    }

    #[test]
    fn records_name_paths_app_ids_and_shortcuts() {
        let fake = |p: &str| Some(p.replace("{6D809377-6AF0-444B-8957-A3773F02200E}", r"C:\Program Files"));
        let path = rot13(r"{6D809377-6AF0-444B-8957-A3773F02200E}\Contoso\Editor.exe");
        let r = parse_record(&path, &data(7, NEW_YEAR), fake).unwrap();
        assert_eq!(r.target, LaunchTarget::Path(r"c:\program files\contoso\editor.exe".into()));
        assert_eq!((r.count, r.last_unix_s), (Some(7), 1_767_225_600.0));

        let app = parse_record(&rot13("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), &data(1, NEW_YEAR), fake).unwrap();
        assert_eq!(app.target, LaunchTarget::AppId("microsoft.windowscalculator_8wekyb3d8bbwe!app".into()));

        let lnk = parse_record(&rot13(r"{0139D44E-6AFE-49F2-8690-3DAFCAE6FFB8}\Contoso\Contoso Notes.lnk"), &data(2, NEW_YEAR), fake).unwrap();
        assert_eq!(lnk.target, LaunchTarget::Shortcut("contoso notes".into()));

        assert!(parse_record(&rot13("UEME_CTLSESSION"), &data(1, NEW_YEAR), fake).is_none());
        assert!(parse_record(&path, &data(3, 0), fake).is_none(), "no time, no record");
        assert!(parse_record(&path, &[0u8; 16], fake).is_none(), "old 16-byte format");
    }

    #[test]
    fn prefetch_names() {
        assert_eq!(prefetch_exe("CONTOSO.EXE-1A2B3C4D.pf").as_deref(), Some("contoso.exe"));
        assert_eq!(prefetch_exe("MY-APP.EXE-0F0F0F0F.pf").as_deref(), Some("my-app.exe"));
        assert_eq!(prefetch_exe("Layout.ini"), None);
        assert_eq!(prefetch_exe("X.EXE-nothex!.pf"), None);
    }

    #[test]
    fn reads_this_users_launch_history() {
        match launch_history() {
            Availability::Value(_) | Availability::NotSupported { .. } => {}
            other => panic!("UserAssist is readable without admin: {other:?}"),
        }
    }
}
