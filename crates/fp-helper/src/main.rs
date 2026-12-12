//! FixPoint elevated helper (spec §6.3).
//!
//! Launched by the app, through the OS elevation prompt when the action needs it, with
//! exactly three arguments: an action ID, its JSON parameters (hex-encoded) and the path of
//! an empty progress file the app created. The action and parameters are checked against
//! the compiled-in allowlist in `fp_model::helper`; anything else is rejected. Progress is
//! written to the file as JSON lines; then the helper exits. It holds no state and accepts
//! no free-form commands (H2, H3), and it only runs fixed system tools with argument arrays.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod events;
#[cfg(windows)]
mod win;

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::process::ExitCode;

use fp_model::helper::{HelperEvent, HelperRequest};

/// Decodes the hex-encoded parameters.
fn unhex(s: &str) -> Result<String, String> {
    if !s.len().is_multiple_of(2) || s.len() > 8192 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("parameters aren't hex".into());
    }
    let bytes: Result<Vec<u8>, _> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16)).collect();
    String::from_utf8(bytes.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// `fixpoint-helper-<pid>-<n>.jsonl`.
fn progress_name_ok(name: &str) -> bool {
    let Some(mid) = name.strip_prefix("fixpoint-helper-").and_then(|r| r.strip_suffix(".jsonl")) else {
        return false;
    };
    let mut parts = mid.split('-');
    let digits = |p: Option<&str>| p.is_some_and(|p| !p.is_empty() && p.len() <= 10 && p.bytes().all(|b| b.is_ascii_digit()));
    digits(parts.next()) && digits(parts.next()) && parts.next().is_none()
}

/// Opens the progress file the app created. It must already exist, be empty, have the
/// expected name and be a plain file (not a link), so an elevated helper can't be pointed
/// at some other file to write into.
fn open_progress(path: &str) -> Result<File, String> {
    let p = Path::new(path);
    if !p.is_absolute() || !p.file_name().and_then(|n| n.to_str()).is_some_and(progress_name_ok) {
        return Err("unexpected progress file name".into());
    }
    let meta = std::fs::symlink_metadata(p).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() != 0 {
        return Err("the progress file isn't a new, plain file".into());
    }
    let mut opts = OpenOptions::new();
    opts.append(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("the progress file is a link".into());
        }
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    opts.open(p).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn perform(req: &HelperRequest) -> HelperEvent {
    win::perform(req)
}

#[cfg(not(windows))]
fn perform(_req: &HelperRequest) -> HelperEvent {
    HelperEvent::Done { ok: false, detail: "FixPoint's repairs run on Windows only.".into(), restart: false }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [action, params, progress] = args.as_slice() else {
        return ExitCode::from(64);
    };
    let Ok(file) = open_progress(progress) else {
        return ExitCode::from(65);
    };
    events::init(file);
    let req = match unhex(params).and_then(|p| HelperRequest::from_args(action, &p)) {
        Ok(r) => r,
        Err(reason) => {
            events::emit(&HelperEvent::Rejected { reason });
            return ExitCode::from(2);
        }
    };
    events::emit(&HelperEvent::Started { action: req.action_id().into() });
    let done = perform(&req);
    let ok = matches!(done, HelperEvent::Done { ok: true, .. });
    events::emit(&done);
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parameters_decode_strictly() {
        assert_eq!(unhex("7b7d").unwrap(), "{}");
        for bad in ["7b7", "zz", "7b 7d"] {
            assert!(unhex(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_actions_off_the_allowlist() {
        for (action, params) in [("cmd.exe", "{}"), ("", "{}"), ("../../etc", "{}"), ("restart-service", r#"{"name":"WinDefend"}"#)] {
            assert!(HelperRequest::from_args(action, params).is_err(), "{action} must be rejected");
        }
    }

    #[test]
    fn progress_file_rules() {
        assert!(progress_name_ok("fixpoint-helper-123-0.jsonl"));
        for bad in ["fixpoint-helper-123.jsonl", "fixpoint-helper-1-2-3.jsonl", "fixpoint-helper-a-1.jsonl", "hosts", "fixpoint-helper--1.jsonl"] {
            assert!(!progress_name_ok(bad), "{bad}");
        }
        let dir = std::env::temp_dir();
        let good = dir.join(format!("fixpoint-helper-{}-900.jsonl", std::process::id()));
        std::fs::write(&good, "").unwrap();
        assert!(open_progress(good.to_str().unwrap()).is_ok());
        std::fs::write(&good, "x").unwrap();
        assert!(open_progress(good.to_str().unwrap()).is_err(), "must be empty");
        let _ = std::fs::remove_file(&good);
        assert!(open_progress(good.to_str().unwrap()).is_err(), "must already exist");
        assert!(open_progress("fixpoint-helper-1-1.jsonl").is_err(), "must be absolute");
    }
}
