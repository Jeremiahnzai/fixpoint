use std::sync::OnceLock;
use std::time::Instant;

use fp_model::{AppInfo, BuildKind, PrivilegeMode};
use fp_platform::{Native, SystemIdentity};

/// Set as the first thing in `run()`, used to measure cold start (§8 budget: ≤ 1.5 s).
pub static PROCESS_START: OnceLock<Instant> = OnceLock::new();

/// Static facts about this build and the machine. Cheap; no sampling.
#[tauri::command]
pub fn app_info() -> AppInfo {
    let platform = Native;
    AppInfo {
        name: "FixPoint".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        os: platform.os(),
        arch: platform.arch().into(),
        // M1 ships no repair path at all, so the honest label is read-only.
        privilege: PrivilegeMode::ReadOnly,
        build: if cfg!(debug_assertions) {
            BuildKind::Debug
        } else {
            BuildKind::Release
        },
    }
}

/// Milliseconds since process start. The UI calls this right after its first paint.
/// `None` if the start time was never recorded, never a made-up `0` (H8).
#[tauri::command]
pub fn startup_elapsed_ms() -> Option<u32> {
    let ms = PROCESS_START
        .get()
        .map(|t| u32::try_from(t.elapsed().as_millis()).unwrap_or(u32::MAX));
    // Measurement hook for scripts/measure.ps1. Does nothing unless the variable is set,
    // so normal runs persist nothing (H1).
    if let (Some(ms), Some(path)) = (ms, std::env::var_os("FIXPOINT_STARTUP_LOG")) {
        let _ = std::fs::write(path, ms.to_string());
    }
    ms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_read_only_and_current_platform() {
        let info = app_info();
        assert_eq!(info.privilege, PrivilegeMode::ReadOnly);
        assert_eq!(info.os, fp_model::Os::current());
        assert!(!info.version.is_empty());
    }

    #[test]
    fn startup_time_is_none_until_recorded() {
        // Tests never call `run()`, so the start time is unset.
        assert_eq!(startup_elapsed_ms(), None);
    }
}
