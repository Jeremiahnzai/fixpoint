//! Walking folders for Cleanup: sizes, large files and the temp-folder clear. Links and
//! junctions are never followed, and on Windows files that live only in the cloud (OneDrive
//! placeholders) are skipped: they take no space on this PC.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fp_model::{FileKind, LargeFile, UserFolder};

use crate::cleanup::TempClean;

/// A bounded walk's result.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Walk {
    pub bytes: f64,
    pub files: u64,
    /// Every entry was read (no cap reached, no folder refused).
    pub complete: bool,
    /// Some folder couldn't be read for lack of permission.
    pub denied: bool,
}

/// `FILE_ATTRIBUTE_OFFLINE`, `_RECALL_ON_OPEN`, `_RECALL_ON_DATA_ACCESS`: not stored here.
#[cfg(windows)]
fn cloud_only(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

#[cfg(not(windows))]
fn cloud_only(_meta: &fs::Metadata) -> bool {
    false
}

fn unix_s(t: SystemTime) -> Option<f64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
}

/// Walks `root` depth-first, calling `on_file` for each local file. Stops after `max`
/// entries or when `stop` says so. Returns (complete, denied).
fn walk(root: &Path, max: u64, stop: &dyn Fn() -> bool, on_file: &mut dyn FnMut(&Path, &fs::Metadata)) -> (bool, bool) {
    let (mut stack, mut seen, mut complete, mut denied) = (vec![root.to_path_buf()], 0u64, true, false);
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                denied |= e.kind() == std::io::ErrorKind::PermissionDenied;
                complete = false;
                continue;
            }
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > max || stop() {
                return (false, denied);
            }
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                if !cloud_only(&meta) {
                    on_file(&entry.path(), &meta);
                }
            }
        }
    }
    (complete, denied)
}

/// Adds up a folder, reading at most `max_entries` entries.
pub fn folder_size(path: &Path, max_entries: u64) -> Walk {
    folder_size_where(path, max_entries, |_| true)
}

/// Adds up the files under `path` that pass `keep`.
pub fn folder_size_where(path: &Path, max_entries: u64, keep: impl Fn(&fs::Metadata) -> bool) -> Walk {
    let mut w = Walk::default();
    let (complete, denied) = walk(path, max_entries, &|| false, &mut |_, m| {
        if keep(m) {
            w.bytes += m.len() as f64;
            w.files += 1;
        }
    });
    Walk { complete, denied, ..w }
}

/// Whether a file was last changed before `cutoff`.
pub fn modified_before(meta: &fs::Metadata, cutoff: SystemTime) -> bool {
    meta.modified().is_ok_and(|t| t < cutoff)
}

/// Adds up the files directly in `dir` whose names pass `keep` (no subfolders).
pub fn files_size(dir: &Path, keep: impl Fn(&str) -> bool) -> Option<f64> {
    let entries = fs::read_dir(dir).ok()?;
    Some(
        entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && keep(&e.file_name().to_string_lossy()))
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len() as f64)
            .sum(),
    )
}

/// What a large-file scan found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LargeScan {
    /// Largest first, at most [`MAX_LARGE_FILES`].
    pub files: Vec<LargeFile>,
    pub scanned: u32,
    pub skipped: Vec<String>,
    pub cancelled: bool,
}

pub const MAX_LARGE_FILES: usize = 500;

/// Lists files of at least `min_bytes` under the given personal folders.
pub fn large_files(
    roots: &[(UserFolder, PathBuf)],
    min_bytes: u64,
    one_drive: Option<&Path>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u32, UserFolder),
) -> LargeScan {
    let mut out = LargeScan::default();
    let mut seen = std::collections::HashSet::new();
    let stop = || cancel.load(Ordering::Relaxed);
    for (folder, root) in roots {
        if stop() {
            break;
        }
        progress(out.scanned, *folder);
        let (complete, denied) = walk(root, 2_000_000, &stop, &mut |path, meta| {
            out.scanned += 1;
            if out.scanned.is_multiple_of(500) {
                progress(out.scanned, *folder);
            }
            if meta.len() < min_bytes || !seen.insert(path.to_string_lossy().to_lowercase()) {
                return;
            }
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let parent = path.parent().unwrap_or(root);
            let rel = parent.strip_prefix(root).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            out.files.push(LargeFile {
                path: path.to_string_lossy().into_owned(),
                kind: FileKind::of(&name),
                name,
                root: *folder,
                folder: rel,
                bytes: meta.len() as f64,
                modified_unix_s: meta.modified().ok().and_then(unix_s),
                in_one_drive: one_drive.is_some_and(|od| path.starts_with(od)),
            });
        });
        if !complete && !stop() {
            let why = if denied { "some folders need permission FixPoint doesn't have" } else { "it was too large to finish" };
            out.skipped.push(format!("Part of {} wasn't scanned: {why}.", root.display()));
        }
    }
    out.cancelled = stop();
    out.files.sort_by(|a, b| b.bytes.total_cmp(&a.bytes));
    out.files.truncate(MAX_LARGE_FILES);
    out
}

/// Deletes files under `dir` not modified for `age`, skipping any a program has open (the
/// delete fails and the file stays). Empty subfolders are removed afterwards. Links are
/// never followed or removed.
pub fn clean_older_than(dir: &Path, age: Duration, now: SystemTime) -> TempClean {
    let mut result = TempClean::default();
    let mut dirs = Vec::new();
    let (mut stack, cutoff) = (vec![dir.to_path_buf()], now.checked_sub(age).unwrap_or(UNIX_EPOCH));
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                dirs.push(path.clone());
                stack.push(path);
                continue;
            }
            let old = entry.metadata().is_ok_and(|m| modified_before(&m, cutoff));
            if !old {
                continue;
            }
            match fs::remove_file(&path) {
                Ok(()) => result.files_removed += 1,
                Err(_) => result.skipped += 1,
            }
        }
    }
    // Deepest first; `remove_dir` only succeeds on empty folders.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = fs::remove_dir(d);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("fp-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("sub/deeper")).unwrap();
        p
    }

    #[test]
    fn sizes_and_large_files() {
        let root = scratch("large");
        fs::write(root.join("small.txt"), vec![0u8; 10]).unwrap();
        fs::write(root.join("sub/movie.mp4"), vec![0u8; 3000]).unwrap();
        fs::write(root.join("sub/deeper/setup.exe"), vec![0u8; 2000]).unwrap();
        let w = folder_size(&root, 1000);
        assert_eq!((w.bytes, w.files, w.complete), (5010.0, 3, true));
        assert!(!folder_size(&root, 2).complete, "the cap stops the walk");

        let cancel = AtomicBool::new(false);
        let mut ticks = 0;
        let scan = large_files(&[(UserFolder::Downloads, root.clone())], 1000, None, &cancel, &mut |_, _| ticks += 1);
        let names: Vec<&str> = scan.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["movie.mp4", "setup.exe"], "largest first, small files left out");
        assert_eq!(scan.files[1].kind, FileKind::Installer);
        assert_eq!(scan.files[1].folder, format!("sub{}deeper", std::path::MAIN_SEPARATOR));
        assert!(ticks >= 1 && !scan.cancelled);

        cancel.store(true, Ordering::Relaxed);
        let stopped = large_files(&[(UserFolder::Downloads, root.clone())], 1000, None, &cancel, &mut |_, _| {});
        assert!(stopped.cancelled && stopped.files.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn temp_clear_keeps_recent_files() {
        let root = scratch("temp");
        fs::write(root.join("old.tmp"), b"x").unwrap();
        fs::write(root.join("sub/deeper/old.log"), b"x").unwrap();
        // Pretend a day has passed for those two, then write one "new" file.
        let later = SystemTime::now() + Duration::from_secs(2 * 86_400);
        let kept = root.join("new.tmp");
        let r = clean_older_than(&root, Duration::from_secs(86_400), later);
        assert_eq!(r.files_removed, 2);
        assert!(!root.join("sub").exists(), "emptied folders go too");
        fs::write(&kept, b"x").unwrap();
        let r = clean_older_than(&root, Duration::from_secs(86_400), SystemTime::now());
        assert_eq!(r.files_removed, 0);
        assert!(kept.exists());
        let _ = fs::remove_dir_all(root);
    }
}
