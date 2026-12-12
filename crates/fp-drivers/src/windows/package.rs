//! Turns a staged package folder into the evidence the trust gate checks: which INF is
//! for the device, its catalog, the catalog's signature, and whether every file matches.

use std::fs;
use std::path::{Path, PathBuf};

use super::trust;
use crate::gate::{DeviceFacts, Package, Signature};
use crate::inf::{self, Host, Inf};

/// Packages are small; anything bigger than this is refused rather than walked.
const MAX_FILES: usize = 4_000;
const MAX_DEPTH: usize = 6;
const MAX_INF_BYTES: u64 = 4 * 1024 * 1024;

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err("The package's folders are nested too deeply".into());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("The package couldn't be read: {e}"))?;
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() {
            return Err("The package contains a link, so it isn't trusted".into());
        }
        if kind.is_dir() {
            walk(&e.path(), depth + 1, out)?;
        } else if kind.is_file() {
            out.push(e.path());
            if out.len() > MAX_FILES {
                return Err("The package has too many files".into());
            }
        }
    }
    Ok(())
}

fn has_ext(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn read_inf(path: &Path) -> Option<Inf> {
    if fs::metadata(path).ok()?.len() > MAX_INF_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(inf::parse(&inf::decode(&bytes)))
}

fn named(p: &Path, name: &str) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
}

/// The INF in `files` that lists one of the device's IDs for this architecture; `want`
/// names it exactly when the caller already knows (at install time).
fn pick_inf(files: &[PathBuf], device: &DeviceFacts, host: &Host, want: Option<&str>) -> Option<(PathBuf, Inf)> {
    let mut first = None;
    for p in files.iter().filter(|p| has_ext(p, "inf") && want.is_none_or(|w| named(p, w))) {
        let Some(parsed) = read_inf(p) else { continue };
        if parsed.ids_for(host.arch).any(|id| device.ids.iter().any(|d| d.eq_ignore_ascii_case(id))) {
            return Some((p.clone(), parsed));
        }
        if first.is_none() {
            first = Some((p.clone(), parsed));
        }
    }
    first
}

/// Gathers the evidence for the gate from a staged folder. `want_inf` pins the INF name
/// (install time); otherwise the one that lists the device is chosen.
pub fn inspect(dir: &Path, device: &DeviceFacts, host: &Host, want_inf: Option<&str>) -> Result<Package, String> {
    let mut files = Vec::new();
    walk(dir, 0, &mut files)?;
    let (inf_path, inf) = pick_inf(&files, device, host, want_inf).ok_or("The package has no driver INF file")?;
    let inf_dir = inf_path.parent().unwrap_or(dir).to_path_buf();
    let inf_name = inf_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let catalog_path = inf.catalog_for(host.arch).and_then(|name| {
        files.iter().find(|p| p.parent() == Some(inf_dir.as_path()) && named(p, name))
    });
    // The package's own files: everything under the INF's folder except the catalog and
    // the downloaded cabinet it was extracted from.
    let members: Vec<PathBuf> = files
        .iter()
        .filter(|p| p.starts_with(&inf_dir) && Some(*p) != catalog_path && !has_ext(p, "cab"))
        .cloned()
        .collect();
    let (signature, unmatched) = match catalog_path {
        Some(cat) => (trust::catalog_signature(cat), trust::uncovered(cat, &members)),
        None => (Signature::Invalid("there's no catalog to check".into()), Vec::new()),
    };
    Ok(Package {
        inf_name,
        inf,
        catalog: catalog_path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()),
        signature,
        files: members.len() as u32,
        unmatched,
    })
}

/// The path of `inf_name` inside a staged folder.
pub fn inf_path(dir: &Path, inf_name: &str) -> Result<PathBuf, String> {
    let mut files = Vec::new();
    walk(dir, 0, &mut files)?;
    files
        .into_iter()
        .find(|p| has_ext(p, "inf") && named(p, inf_name))
        .ok_or_else(|| format!("{inf_name} isn't in the package"))
}
