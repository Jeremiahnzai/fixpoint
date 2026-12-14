//! Folders an app left behind after a verified uninstall. Only listed, never removed
//! automatically (H6): the user ticks what goes to the Recycle Bin. A folder is offered only
//! if it is named after the app (or is its old install folder), sits inside a known place
//! apps keep files, isn't shared with an app that is still installed, and isn't a link.

use std::fs;
use std::path::{Path, PathBuf};

use fp_model::uninstall::path_within;
use fp_model::LeftoverFolder;
use fp_platform::files::folder_size;
use fp_platform::LeftoverRoot;

use super::fuse::plain_name;

/// Folder names that hold many apps' files, never offered whatever the app was called.
const SHARED: [&str; 16] = [
    "microsoft", "windows", "common files", "windowsapps", "package cache", "packages", "programs", "temp",
    "microsoft.net", "windows defender", "windows nt", "installshield installation information", "msbuild",
    "reference assemblies", "users", "default",
];

pub struct LeftoverQuery<'a> {
    pub name: &'a str,
    pub publisher: Option<&'a str>,
    /// Where the app said it was installed, when that was specific.
    pub install_location: Option<&'a str>,
    /// Install folders of apps still installed; never offered, nor anything holding them.
    pub still_installed: &'a [String],
}

/// Leftover folders that exist now, with their sizes, largest first.
pub fn find_leftovers(q: &LeftoverQuery, roots: &[LeftoverRoot], max_entries: u64) -> Vec<LeftoverFolder> {
    let mut found: Vec<(PathBuf, &LeftoverRoot)> = Vec::new();
    for (path, root) in candidates(q, roots) {
        let key = lower(&path);
        if !safe(&path, root, q, roots) || found.iter().any(|(p, _)| path_within(&key, &lower(p)) || path_within(&lower(p), &key)) {
            continue;
        }
        found.push((path, root));
    }
    let mut out: Vec<LeftoverFolder> = found
        .into_iter()
        .map(|(path, root)| {
            let walk = folder_size(&path, max_entries);
            LeftoverFolder {
                path: path.to_string_lossy().into_owned(),
                bytes: walk.complete.then_some(walk.bytes),
                needs_admin: root.needs_admin,
                location: root.label.into(),
            }
        })
        .collect();
    out.sort_by(|a, b| b.bytes.unwrap_or(-1.0).total_cmp(&a.bytes.unwrap_or(-1.0)));
    out
}

fn lower(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Folder names the app may have used: its name as registered, and without version or
/// architecture ("Zoom Workplace (64-bit)" → "Zoom Workplace").
fn names(name: &str) -> Vec<String> {
    let mut v = vec![name.trim().to_owned(), plain_name(name)];
    v.retain(|n| n.len() >= 3 && !n.contains(['\\', '/', ':']) && n != "." && n != "..");
    v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    v
}

/// "Contoso Ltd." → "Contoso Ltd.", "Contoso".
fn publisher_names(publisher: &str) -> Vec<String> {
    let first: String = publisher.split_whitespace().next().unwrap_or("").trim_end_matches([',', '.']).to_owned();
    names(publisher).into_iter().chain(std::iter::once(first)).filter(|n| n.len() >= 3).collect()
}

fn candidates<'r>(q: &LeftoverQuery, roots: &'r [LeftoverRoot]) -> Vec<(PathBuf, &'r LeftoverRoot)> {
    let mut out = Vec::new();
    if let Some(loc) = q.install_location {
        let loc = PathBuf::from(loc.trim().trim_end_matches('\\'));
        // Deepest root first, so `AppData\Local\Programs\X` is labelled by its own root.
        let mut inside: Vec<&LeftoverRoot> = roots.iter().filter(|r| path_within(&lower(&loc), &lower(&r.path))).collect();
        inside.sort_by_key(|r| std::cmp::Reverse(r.path.as_os_str().len()));
        if let Some(root) = inside.first() {
            out.push((loc, *root));
        }
    }
    let app_names = names(q.name);
    let publishers = q.publisher.map(publisher_names).unwrap_or_default();
    for root in roots {
        for n in &app_names {
            out.push((root.path.join(n), root));
            for p in &publishers {
                out.push((root.path.join(p).join(n), root));
            }
        }
    }
    out
}

fn safe(path: &Path, root: &LeftoverRoot, q: &LeftoverQuery, roots: &[LeftoverRoot]) -> bool {
    let p = lower(path);
    let Some(last) = path.file_name().map(|n| n.to_string_lossy().to_lowercase()) else { return false };
    let is_dir = fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    is_dir
        && p != lower(&root.path)
        && path_within(&p, &lower(&root.path))
        && !SHARED.contains(&last.as_str())
        && !roots.iter().any(|r| path_within(&lower(&r.path), &p))
        && !q.still_installed.iter().any(|s| {
            let s = s.trim_end_matches('\\').to_lowercase();
            path_within(&s, &p) || path_within(&p, &s)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fp-leftovers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn root(path: &Path, label: &'static str) -> LeftoverRoot {
        LeftoverRoot { path: path.to_path_buf(), label, needs_admin: label != "AppData" }
    }

    #[test]
    fn finds_named_folders_but_never_shared_or_still_used_ones() {
        let base = scratch("named");
        let (pf, data) = (base.join("Program Files"), base.join("AppData"));
        for d in [pf.join("Editor"), pf.join("Contoso").join("Editor"), pf.join("Microsoft"), pf.join("Shared Tool")] {
            fs::create_dir_all(d).unwrap();
        }
        fs::create_dir_all(data.join("Editor")).unwrap();
        fs::write(data.join("Editor").join("settings.json"), vec![0u8; 2048]).unwrap();
        let roots = [root(&pf, "Program Files"), root(&data, "AppData")];
        let still = vec![pf.join("Shared Tool").to_string_lossy().into_owned()];
        let q = LeftoverQuery { name: "Editor (64-bit)", publisher: Some("Contoso Ltd."), install_location: None, still_installed: &still };
        let found = find_leftovers(&q, &roots, 10_000);
        let paths: Vec<_> = found.iter().map(|f| f.path.to_lowercase()).collect();
        assert_eq!(found.len(), 3, "{paths:?}");
        assert_eq!(found[0].bytes, Some(2048.0));
        assert_eq!(found[0].location, "AppData");
        assert!(!found[0].needs_admin);
        assert!(paths.iter().all(|p| !p.ends_with("microsoft")));

        let q = LeftoverQuery { name: "Microsoft", publisher: None, install_location: None, still_installed: &[] };
        assert!(find_leftovers(&q, &roots, 10_000).is_empty(), "shared folders are never offered");
        let q = LeftoverQuery { name: "Shared Tool", publisher: None, install_location: None, still_installed: &still };
        assert!(find_leftovers(&q, &roots, 10_000).is_empty(), "another app still lives there");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn install_folder_counts_only_inside_a_known_place() {
        let base = scratch("location");
        let pf = base.join("Program Files");
        fs::create_dir_all(pf.join("Odd Name")).unwrap();
        fs::create_dir_all(base.join("Elsewhere")).unwrap();
        let roots = [root(&pf, "Program Files")];
        let inside = pf.join("Odd Name").to_string_lossy().into_owned();
        let q = LeftoverQuery { name: "Tool", publisher: None, install_location: Some(&inside), still_installed: &[] };
        assert_eq!(find_leftovers(&q, &roots, 10_000).len(), 1);
        let outside = base.join("Elsewhere").to_string_lossy().into_owned();
        let q = LeftoverQuery { name: "Tool", publisher: None, install_location: Some(&outside), still_installed: &[] };
        assert!(find_leftovers(&q, &roots, 10_000).is_empty());
        let root_itself = pf.to_string_lossy().into_owned();
        let q = LeftoverQuery { name: "Tool", publisher: None, install_location: Some(&root_itself), still_installed: &[] };
        assert!(find_leftovers(&q, &roots, 10_000).is_empty());
        let _ = fs::remove_dir_all(base);
    }
}
