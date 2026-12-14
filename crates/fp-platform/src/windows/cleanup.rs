//! The Windows cleanup probe: installed apps (desktop and Store) with launch history, junk
//! locations and their sizes, the Recycle Bin and the personal folders.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use fp_model::uninstall::path_within;
use fp_model::{Availability, DriveSpace, JunkKind, RecycleBinInfo, RecycleOutcome, UserFolder};

use super::apps::{self, Places};
use super::ffi::wide;
use super::registry::{self, HKEY_LOCAL_MACHINE, VIEW_64};
use super::{known, launches, shell, store};
use crate::cleanup::{AppId, CleanupProbe, LeftoverRoot, RawInventory, TempClean};
use crate::files;

/// Time FixPoint spends adding up app folders before falling back to reported sizes.
const MEASURE_BUDGET: Duration = Duration::from_secs(12);
/// Temp files changed more recently than this are left alone: something may be using them.
const TEMP_AGE: Duration = Duration::from_secs(24 * 3600);
const MAX_ENTRIES: u64 = 400_000;

#[link(name = "kernel32")]
extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, available: *mut u64, total: *mut u64, free: *mut u64) -> i32;
}

#[derive(Default)]
pub(crate) struct WinCleanup;

fn path_of(id: &str) -> Option<PathBuf> {
    known::folder(id)
}

/// The user's temp folder, only if it's where Windows normally puts it.
fn user_temp() -> Result<PathBuf, String> {
    let temp = std::env::temp_dir();
    let local = path_of(known::LOCAL_APP_DATA).ok_or("This user's AppData folder couldn't be found")?;
    let expected = local.join("Temp");
    let real = std::fs::canonicalize(&temp).map_err(|e| e.to_string())?;
    if path_within(&real.to_string_lossy(), &expected.to_string_lossy()) {
        Ok(temp)
    } else {
        Err(format!("Your temp folder is in an unusual place ({}), so FixPoint leaves it alone", temp.display()))
    }
}

/// Size of a folder for a junk category: permission problems become `PermissionRequired`.
fn sized(path: &Path) -> (Availability<f64>, bool) {
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => return (Availability::Value(m.len() as f64), false),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return (Availability::PermissionRequired, false),
        Err(_) => return (Availability::Value(0.0), false),
    }
    let w = files::folder_size(path, MAX_ENTRIES);
    if w.denied && w.files == 0 {
        (Availability::PermissionRequired, false)
    } else {
        (Availability::Value(w.bytes), !w.complete)
    }
}

/// Adds several locations; any unreadable one makes the total a lower bound.
fn sized_all(paths: &[PathBuf]) -> (Availability<f64>, bool) {
    let (mut total, mut partial, mut any) = (0.0, false, false);
    for p in paths {
        match sized(p) {
            (Availability::Value(b), part) => {
                total += b;
                partial |= part;
                any = true;
            }
            _ => partial = true,
        }
    }
    if any {
        (Availability::Value(total), partial)
    } else {
        (Availability::PermissionRequired, false)
    }
}

fn os_installed() -> Option<f64> {
    let e = registry::entry(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", VIEW_64).ok()??;
    e.dword("InstallDate").filter(|d| *d > 0).map(f64::from)
}

fn maker() -> Option<String> {
    let e = registry::entry(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\BIOS", VIEW_64).ok()??;
    e.string("SystemManufacturer").filter(|m| !m.eq_ignore_ascii_case("To be filled by O.E.M."))
}

impl CleanupProbe for WinCleanup {
    fn inventory(&mut self, measure: bool) -> Availability<RawInventory> {
        let places = Places::read();
        let mut apps = match apps::desktop_apps(measure, MEASURE_BUDGET, &places) {
            Ok(a) => a,
            Err(e) => return Availability::Error(e),
        };
        let mut notes = Vec::new();
        match store::store_apps(measure) {
            Ok(s) => apps.extend(s),
            Err(e) => notes.push(format!("Store apps aren't listed: {e}.")),
        }
        Availability::Value(RawInventory {
            apps,
            launches: launches::launch_history(),
            prefetch: launches::prefetch(Path::new(&places.windows)),
            maker: maker(),
            os_installed_unix_s: os_installed(),
            notes,
        })
    }

    fn installed(&mut self, id: &AppId) -> Availability<bool> {
        let r = match id {
            AppId::Desktop { machine, wow64, key } => apps::still_registered(*machine, *wow64, key),
            AppId::Store { full_name } => store::still_installed(full_name),
        };
        r.map_or_else(Availability::Error, Availability::Value)
    }

    fn remove_store_app(&mut self, full_name: &str) -> Result<(), String> {
        store::remove(full_name)
    }

    fn drive_space(&mut self) -> Availability<DriveSpace> {
        let win = path_of(known::WINDOWS).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mount: String = win.to_string_lossy().chars().take(2).collect();
        let root = wide(format!(r"{mount}\"));
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        // SAFETY: a NUL-terminated root path and three valid out pointers.
        if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } == 0 || total == 0 {
            return Availability::Error(format!("Free space on {mount} couldn't be read"));
        }
        Availability::Value(DriveSpace { mount, total_bytes: total as f64, free_bytes: avail as f64 })
    }

    fn junk_sizes(&mut self) -> Vec<(JunkKind, Availability<f64>, bool)> {
        let win = path_of(known::WINDOWS).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let local = path_of(known::LOCAL_APP_DATA);
        let data = path_of(known::PROGRAM_DATA);
        let cutoff = SystemTime::now().checked_sub(TEMP_AGE).unwrap_or(SystemTime::UNIX_EPOCH);
        JunkKind::ALL
            .iter()
            .map(|&kind| {
                let (size, partial) = match kind {
                    JunkKind::UserTemp => match user_temp() {
                        Ok(t) => {
                            let w = files::folder_size_where(&t, MAX_ENTRIES, |m| files::modified_before(m, cutoff));
                            (Availability::Value(w.bytes), !w.complete)
                        }
                        Err(e) => (Availability::not_supported(e), false),
                    },
                    JunkKind::WindowsTemp => sized(&win.join("Temp")),
                    JunkKind::UpdateCleanup => {
                        (Availability::not_supported("Windows works this size out during the cleanup itself"), false)
                    }
                    JunkKind::DeliveryOptimization => {
                        let svc = win.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache");
                        sized_all(&[svc, win.join(r"SoftwareDistribution\DeliveryOptimization")])
                    }
                    JunkKind::Thumbnails => match local.as_ref().map(|l| l.join(r"Microsoft\Windows\Explorer")) {
                        Some(dir) => {
                            let thumbs = |n: &str| n.starts_with("thumbcache_") && n.ends_with(".db");
                            (files::files_size(&dir, thumbs).map_or(Availability::PermissionRequired, Availability::Value), false)
                        }
                        None => (Availability::not_supported("This user's AppData folder couldn't be found"), false),
                    },
                    JunkKind::CrashDumps => {
                        let mut paths = vec![win.join("Minidump"), win.join("MEMORY.DMP")];
                        if let Some(d) = &data {
                            paths.push(d.join(r"Microsoft\Windows\WER\ReportArchive"));
                            paths.push(d.join(r"Microsoft\Windows\WER\ReportQueue"));
                        }
                        sized_all(&paths)
                    }
                };
                (kind, size, partial)
            })
            .collect()
    }

    fn clean_user_temp(&mut self) -> Result<TempClean, String> {
        let dir = user_temp()?;
        Ok(files::clean_older_than(&dir, TEMP_AGE, SystemTime::now()))
    }

    fn recycle_bin(&mut self) -> Availability<RecycleBinInfo> {
        shell::recycle_bin()
    }

    fn empty_recycle_bin(&mut self) -> Result<(), String> {
        shell::empty_recycle_bin()
    }

    fn user_folders(&mut self) -> Vec<(UserFolder, PathBuf)> {
        [
            (UserFolder::Downloads, known::DOWNLOADS),
            (UserFolder::Desktop, known::DESKTOP),
            (UserFolder::Videos, known::VIDEOS),
            (UserFolder::Documents, known::DOCUMENTS),
        ]
        .into_iter()
        .filter_map(|(f, id)| path_of(id).filter(|p| p.is_dir()).map(|p| (f, p)))
        .collect()
    }

    fn one_drive(&mut self) -> Option<PathBuf> {
        std::env::var_os("OneDrive").map(PathBuf::from).filter(|p| p.is_dir())
    }

    fn recycle(&mut self, path: &Path) -> RecycleOutcome {
        shell::recycle(path)
    }

    fn open_folder(&mut self, path: &Path) -> Result<(), String> {
        shell::show_in_folder(path)
    }

    fn leftover_roots(&mut self) -> Vec<LeftoverRoot> {
        let mut out = Vec::new();
        let mut add = |id: &str, label: &'static str, needs_admin: bool, sub: Option<&str>| {
            if let Some(p) = path_of(id) {
                let path = sub.map_or_else(|| p.clone(), |s| p.join(s));
                if path.is_dir() && !out.iter().any(|r: &LeftoverRoot| r.path == path) {
                    out.push(LeftoverRoot { path, label, needs_admin });
                }
            }
        };
        add(known::PROGRAM_FILES, "Program Files", true, None);
        add(known::PROGRAM_FILES_X86, "Program Files", true, None);
        add(known::PROGRAM_DATA, "ProgramData", true, None);
        add(known::LOCAL_APP_DATA, "AppData", false, None);
        add(known::LOCAL_APP_DATA, "AppData", false, Some("Programs"));
        add(known::ROAMING_APP_DATA, "AppData", false, None);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_space_junk_sizes_and_folders_without_changing_anything() {
        let mut p = WinCleanup;
        let space = p.drive_space();
        assert!(matches!(&space, Availability::Value(d) if d.total_bytes > 0.0 && d.mount.ends_with(':')), "{space:?}");
        let sizes = p.junk_sizes();
        assert_eq!(sizes.len(), JunkKind::ALL.len());
        assert!(sizes.iter().any(|(k, s, _)| *k == JunkKind::UpdateCleanup && matches!(s, Availability::NotSupported { .. })));
        assert!(!p.leftover_roots().is_empty());
        assert!(matches!(p.installed(&AppId::Desktop { machine: true, wow64: false, key: "NoSuchApp-FixPoint".into() }), Availability::Value(false)));
    }
}
