//! H7: "Fixed" only when verified. `Outcome::VerifiedFixed` may be written in exactly one
//! place, `fp-repair/src/verify.rs`, behind the `Verified` proof. This scans every other Rust
//! source in the workspace that could build a repair result.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn verified_fixed_is_only_constructed_in_verify_rs() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = crate_dir.join("../..");
    let mut files = Vec::new();
    for dir in ["crates/fp-repair/src", "crates/fp-helper/src", "crates/fp-engine/src", "apps/desktop/src-tauri/src"] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 10, "the scan found the sources");
    let allowed = crate_dir.join("src").join("verify.rs");
    let mut offenders = Vec::new();
    for f in &files {
        let text = fs::read_to_string(f).unwrap_or_default();
        if text.contains("VerifiedFixed") && fs::canonicalize(f).ok() != fs::canonicalize(&allowed).ok() {
            offenders.push(f.display().to_string());
        }
    }
    assert!(offenders.is_empty(), "VerifiedFixed outside verify.rs: {offenders:?}");
}
