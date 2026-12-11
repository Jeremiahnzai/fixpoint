//! H9 proof: screen time records executable names and durations only.
//!
//! Scans every Rust source file of the app (all crates and the Tauri shell) for the APIs
//! that read window titles, window names, document names or accessibility text. If any
//! appears, this test fails. The forbidden names are split below so this file can't
//! match itself, and test files are not scanned.

use std::fs;
use std::path::{Path, PathBuf};

/// APIs that can return a window's title or text, per platform.
const FORBIDDEN: &[&str] = &[
    // Windows
    concat!("GetWindow", "Text"),           // GetWindowTextW/A, GetWindowTextLengthW
    concat!("InternalGet", "WindowText"),
    concat!("WM_", "GETTEXT"),
    concat!("GetClass", "Name"),            // not a title, but not needed either
    concat!("IUI", "Automation"),           // UI Automation exposes names and values
    concat!("Accessible", "ObjectFromWindow"),
    // X11 / EWMH
    concat!("WM_", "NAME"),                 // also matches _NET_WM_NAME
    concat!("_NET_WM_", "VISIBLE_NAME"),
    concat!("WM_ICON", "_NAME"),
    concat!("get_wm", "_name"),
    // macOS
    concat!("kCGWindow", "Name"),
    concat!("AX", "Title"),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if !matches!(name, "target" | "tests" | "node_modules" | "gen") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_source_file_reads_window_titles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    rust_files(&root.join("apps/desktop/src-tauri/src"), &mut files);
    assert!(files.len() >= 20, "expected to scan the whole workspace, found {} files", files.len());

    let mut saw_foreground_code = false;
    let mut violations = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_default();
        saw_foreground_code |= text.contains("GetForegroundWindow") || text.contains("_NET_ACTIVE_WINDOW");
        for (n, line) in text.lines().enumerate() {
            for api in FORBIDDEN {
                if line.contains(api) {
                    violations.push(format!("{}:{}: {api}", file.display(), n + 1));
                }
            }
        }
    }
    assert!(saw_foreground_code, "the foreground-tracking code wasn't among the scanned files");
    assert!(violations.is_empty(), "window-title APIs found (H9):\n{}", violations.join("\n"));
}
