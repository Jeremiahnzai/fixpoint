//! FixPoint elevated helper (spec §6.3).
//!
//! Launched by the UI through the OS-native elevation prompt with exactly one action
//! ID and typed JSON parameters. It checks the action against a compiled-in allowlist,
//! streams progress as JSON lines on stdout, and exits. It holds no state and accepts
//! no free-form commands (H2, H3).
//!
//! Status (M1): the allowlist is empty, so every request is rejected. Actions are added
//! one by one in M6, each with its own parameter validation.

use std::process::ExitCode;

/// Action IDs this helper will execute. Empty until M6.
const ALLOWLIST: &[&str] = &[];

fn is_allowed(action: &str) -> bool {
    ALLOWLIST.contains(&action)
}

fn main() -> ExitCode {
    let Some(action) = std::env::args().nth(1) else {
        eprintln!("usage: fp-helper <action-id> <json-params>");
        return ExitCode::from(64);
    };
    if !is_allowed(&action) {
        let line = serde_json::json!({
            "event": "rejected",
            "action": action,
            "reason": "action is not on the allowlist",
        });
        println!("{line}");
        return ExitCode::from(2);
    }
    // Unreachable while the allowlist is empty.
    ExitCode::from(70)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_everything_until_actions_are_added() {
        for id in ["restart-service", "", "cmd.exe /c del", "../../etc"] {
            assert!(!is_allowed(id), "{id} must be rejected");
        }
    }
}
