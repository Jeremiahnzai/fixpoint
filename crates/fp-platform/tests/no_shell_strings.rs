//! H3 proof: processes start only from the three launcher modules, never through a shell.
//!
//! Scans every Rust source file of the app (all crates and the Tauri shell). A process may be
//! created only in the files listed in `LAUNCHERS`, each of which runs fixed programs with
//! argument arrays. No source may name a shell. The patterns are split so this file can't
//! match itself. Test files, and inline `#[cfg(test)]` modules (which name shells only to
//! check they're rejected), are not scanned.

use std::fs;
use std::path::{Path, PathBuf};

const LAUNCHERS: &[&str] = &[
    "crates/fp-platform/src/exec.rs",  // read-only tools on Linux and macOS
    "crates/fp-helper/src/win/exec.rs", // the elevated helper's allowlisted programs
    "crates/fp-repair/src/launch.rs",   // starts fp-helper itself
];

const SPAWN: &[&str] = &[concat!("Command", "::new"), concat!("Shell", "Execute"), concat!("Create", "Process")];

const SHELLS: &[&str] = &[
    concat!("\"/bin/", "sh\""),
    concat!("\"/bin/", "bash\""),
    concat!("\"sh", "\", \"-c\""),
    concat!("\"cmd", ".exe\""),
    concat!("\"power", "shell"),
    concat!("\"pw", "sh"),
    concat!("\"cmd", "\", \"/c\""),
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
fn processes_start_only_from_the_launchers_and_never_through_a_shell() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    rust_files(&root.join("apps/desktop/src-tauri/src"), &mut files);
    assert!(files.len() >= 20, "expected to scan the whole workspace, found {} files", files.len());

    let mut violations = Vec::new();
    let mut launchers_seen = 0;
    for file in &files {
        let rel = file.strip_prefix(&root).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let text = fs::read_to_string(file).unwrap_or_default();
        let is_launcher = LAUNCHERS.contains(&rel.as_str());
        launchers_seen += usize::from(is_launcher);
        let lines: Vec<&str> = text.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let next = lines.get(n + 1).map_or("", |l| l.trim_start());
            if line.trim() == "#[cfg(test)]" && (next.starts_with("mod ") || next.starts_with("#[path")) {
                break; // the tests module closes the file by convention
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            if !is_launcher && SPAWN.iter().any(|p| line.contains(p)) {
                violations.push(format!("{rel}:{}: starts a process outside the launchers", n + 1));
            }
            if let Some(s) = SHELLS.iter().find(|p| line.contains(*p)) {
                violations.push(format!("{rel}:{}: names a shell ({s})", n + 1));
            }
        }
    }
    assert_eq!(launchers_seen, LAUNCHERS.len(), "a launcher file moved; update LAUNCHERS");
    assert!(violations.is_empty(), "H3 violations:\n{}", violations.join("\n"));
}
