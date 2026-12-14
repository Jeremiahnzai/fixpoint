//! Desktop apps from the Windows Uninstall keys (`HKLM`, its 32-bit `WOW6432Node` view and
//! `HKCU`), as Settings › Apps lists them: system components and updates are left out.
//! Each app's uninstaller is parsed and checked here so the UI can say up front whether
//! FixPoint can start it; the helper checks it all again before running anything.

use std::path::Path;
use std::time::{Duration, Instant};

use fp_model::uninstall::{self, UninstallCommand};
use fp_model::{AppIconSource, AppSize, SizeSource, UninstallSupport};

use super::known;
use super::registry::{self, Entry, Hkey, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, VIEW_32, VIEW_64};
use crate::cleanup::{AppId, RawApp};
use crate::files;

pub(crate) const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
/// Entries that are updates to another product, not apps.
const UPDATE_TYPES: [&str; 4] = ["update", "hotfix", "security update", "service pack"];

/// Where things live on this PC, from Windows' known folders.
pub(crate) struct Places {
    pub program_files: Vec<String>,
    pub package_cache: Option<String>,
    pub app_data: Vec<String>,
    pub windows: String,
    /// Broad folders an `InstallLocation` must not be.
    pub system_roots: Vec<String>,
}

impl Places {
    pub(crate) fn read() -> Self {
        let get = |id| known::folder(id).map(|p| p.to_string_lossy().into_owned());
        let program_files: Vec<String> = [known::PROGRAM_FILES, known::PROGRAM_FILES_X86].into_iter().filter_map(get).collect();
        let data = get(known::PROGRAM_DATA);
        let app_data: Vec<String> = [known::LOCAL_APP_DATA, known::ROAMING_APP_DATA].into_iter().filter_map(get).collect();
        let mut system_roots = program_files.clone();
        system_roots.extend(app_data.iter().cloned());
        system_roots.extend([data.clone(), get(known::PROFILE), get(known::USERS)].into_iter().flatten());
        system_roots.extend(app_data.iter().map(|a| format!(r"{a}\Programs")));
        Self {
            package_cache: data.map(|d| format!(r"{d}\Package Cache")),
            windows: get(known::WINDOWS).unwrap_or_else(|| r"C:\Windows".into()),
            program_files,
            app_data,
            system_roots,
        }
    }

    pub(crate) fn usable_location(&self, loc: &str) -> bool {
        let roots: Vec<&str> = self.system_roots.iter().map(String::as_str).collect();
        uninstall::install_location_usable(loc, &roots, &self.windows)
    }

    /// Folders an uninstaller may be started from (H3), the same rule the helper applies:
    /// Program Files and Windows Installer's package cache; for per-user apps (which run
    /// without administrator rights) also their install folder and AppData. An app installed
    /// for all users never runs elevated from a folder a standard user could change.
    fn roots(&self) -> uninstall::UninstallerRoots<'_> {
        uninstall::UninstallerRoots {
            program_files: &self.program_files,
            package_cache: self.package_cache.as_deref(),
            app_data: &self.app_data,
            windows: &self.windows,
        }
    }

    /// Folders whose programs count as the app's own when matching its icon and launches:
    /// the uninstaller folders, by the same machine-wide/per-user split.
    fn allowed<'a>(&'a self, machine: bool, location: Option<&'a str>) -> Vec<&'a str> {
        let mut out: Vec<&'a str> = self.program_files.iter().map(String::as_str).collect();
        out.extend(self.package_cache.as_deref());
        if !machine {
            out.extend(location);
            out.extend(self.app_data.iter().map(String::as_str));
        }
        out
    }
}

fn lower_dir(p: &Path) -> Option<String> {
    p.parent().map(|d| d.to_string_lossy().trim_end_matches('\\').to_lowercase())
}

/// Programs that aren't the app itself: uninstallers, updaters, crash reporters.
fn generic_exe(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["unins", "uninst", "setup", "update", "crash", "helper", "elevate"].iter().any(|p| n.starts_with(p)) || n.contains("uninstall")
}

/// `"C:\…\app.exe",0` → `C:\…\app.exe`.
fn icon_path(display_icon: &str) -> String {
    let s = display_icon.trim();
    let s = match s.rsplit_once(',') {
        Some((p, idx)) if idx.trim().trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) => p,
        _ => s,
    };
    s.trim().trim_matches('"').to_owned()
}

/// `20231105` → `2023-11-05`.
fn install_date(raw: &str) -> Option<String> {
    let ok = raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_digit());
    let date = format!("{}-{}-{}", raw.get(0..4)?, raw.get(4..6)?, raw.get(6..8)?);
    (ok && fp_model::LocalDate::parse(&date).is_some()).then_some(date)
}

/// Checks a parsed uninstaller against the allowed folders, as the helper will.
fn check_uninstaller(cmd: Result<UninstallCommand, String>, machine: bool, location: Option<&str>, places: &Places) -> UninstallSupport {
    match cmd {
        Ok(UninstallCommand::Msi { .. }) => UninstallSupport::Supported { admin: machine },
        Ok(UninstallCommand::Exe { path, .. }) => {
            let Ok(real) = std::fs::canonicalize(&path) else {
                return UninstallSupport::Unsupported { reason: "Its uninstaller is missing from this PC.".into() };
            };
            let real = real.to_string_lossy().into_owned();
            if uninstall::uninstaller_allowed(&real, machine, location, &places.roots()) {
                UninstallSupport::Supported { admin: machine }
            } else {
                UninstallSupport::Unsupported {
                    reason: "Its uninstaller is outside the folders FixPoint starts programs from. Remove it in Windows Settings › Apps.".into(),
                }
            }
        }
        Err(why) => UninstallSupport::Unsupported { reason: format!("{why}. Remove it in Windows Settings › Apps.") },
    }
}

/// Lists the desktop apps. With `measure`, folders of apps are added up within `budget`.
pub(crate) fn desktop_apps(measure: bool, budget: Duration, places: &Places) -> Result<Vec<RawApp>, String> {
    let started = Instant::now();
    let views: [(Hkey, u32, bool, bool); 3] =
        [(HKEY_LOCAL_MACHINE, VIEW_64, true, false), (HKEY_LOCAL_MACHINE, VIEW_32, true, true), (HKEY_CURRENT_USER, VIEW_64, false, false)];
    let mut apps: Vec<RawApp> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut read_any = false;
    for (root, view, machine, wow64) in views {
        let Ok(keys) = registry::subkeys(root, UNINSTALL, view) else { continue };
        read_any = true;
        for key in keys {
            let Ok(Some(e)) = registry::entry(root, &format!(r"{UNINSTALL}\{key}"), view) else { continue };
            let Some(app) = read_app(&e, AppId::Desktop { machine, wow64, key: key.clone() }, places) else { continue };
            if !seen.insert((app.name.to_lowercase(), app.version.clone())) {
                continue;
            }
            apps.push(app);
        }
    }
    if !read_any {
        return Err("Windows didn't let FixPoint read the list of installed apps".into());
    }
    if measure {
        for app in &mut apps {
            if started.elapsed() >= budget {
                break;
            }
            let Some(loc) = app.install_location.clone() else { continue };
            let walk = files::folder_size(Path::new(&loc), 200_000);
            if walk.complete && walk.files > 0 {
                app.size = Some(AppSize { bytes: walk.bytes, source: SizeSource::Measured });
            }
        }
    }
    Ok(apps)
}

fn read_app(e: &Entry, id: AppId, places: &Places) -> Option<RawApp> {
    let name = e.string("DisplayName")?;
    if e.dword("SystemComponent") == Some(1) || e.string("ParentKeyName").is_some() {
        return None;
    }
    if e.string("ReleaseType").is_some_and(|t| UPDATE_TYPES.contains(&t.to_lowercase().as_str())) {
        return None;
    }
    let AppId::Desktop { machine, ref key, .. } = id else { return None };
    let location = e.string("InstallLocation").map(|l| l.trim_matches('"').trim_end_matches('\\').to_owned()).filter(|l| places.usable_location(l));
    let msi = e.dword("WindowsInstaller") == Some(1);
    let uninstall_string = e.string("UninstallString");
    let support = if e.dword("NoRemove") == Some(1) {
        UninstallSupport::Unsupported { reason: "Its maker marked it as not removable.".into() }
    } else if uninstall_string.is_none() && !msi {
        UninstallSupport::Unsupported { reason: "No uninstaller is registered for it.".into() }
    } else {
        let parsed = uninstall::parse(uninstall_string.as_deref().unwrap_or_default(), msi, key);
        check_uninstaller(parsed, machine, location.as_deref(), places)
    };

    let mut dirs: Vec<String> = location.iter().map(|l| l.to_lowercase()).collect();
    let mut exes: Vec<String> = Vec::new();
    let icon_file = e.string("DisplayIcon").map(|i| icon_path(&i)).filter(|p| Path::new(p).is_file());
    let trusted = |p: &str| {
        let roots = places.allowed(machine, location.as_deref());
        roots.iter().any(|r| uninstall::path_within(p, r)) && !places.package_cache.as_deref().is_some_and(|c| uninstall::path_within(p, c))
    };
    if let Some(icon) = icon_file.as_deref().filter(|p| p.to_lowercase().ends_with(".exe") && trusted(p)) {
        let file = Path::new(icon).file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !generic_exe(&file) {
            exes.push(file);
            dirs.extend(lower_dir(Path::new(icon)));
        }
    }
    if let Some(loc) = &location {
        if let Ok(entries) = std::fs::read_dir(loc) {
            let found = entries.flatten().map(|f| f.file_name().to_string_lossy().to_lowercase());
            exes.extend(found.filter(|n| n.ends_with(".exe") && !generic_exe(n)).take(40));
        }
    }
    exes.sort();
    exes.dedup();
    dirs.sort();
    dirs.dedup();
    let reported = e.dword("EstimatedSize").filter(|kb| *kb > 0).map(|kb| AppSize { bytes: f64::from(kb) * 1024.0, source: SizeSource::Reported });
    let icon = icon_file
        .filter(|p| [".exe", ".ico", ".dll"].iter().any(|x| p.to_lowercase().ends_with(x)))
        .or_else(|| location.as_ref().and_then(|l| exes.first().map(|x| format!(r"{l}\{x}"))))
        .map(|path| AppIconSource::Exe { path });
    Some(RawApp {
        name,
        publisher: e.string("Publisher"),
        version: e.string("DisplayVersion"),
        install_date: e.string("InstallDate").and_then(|d| install_date(&d)),
        size: reported,
        icon,
        uninstall: support,
        install_location: location,
        dirs,
        exes,
        family: None,
        id,
    })
}

/// Whether a desktop app's Uninstall entry is still there.
pub(crate) fn still_registered(machine: bool, wow64: bool, key: &str) -> Result<bool, String> {
    let root = if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let view = if wow64 { VIEW_32 } else { VIEW_64 };
    match registry::entry(root, &format!(r"{UNINSTALL}\{key}"), view) {
        Ok(Some(e)) => Ok(e.string("DisplayName").is_some()),
        Ok(None) => Ok(false),
        Err(e) => Err(format!("The Uninstall entry couldn't be read ({e:?})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_parsers() {
        assert_eq!(icon_path(r#""C:\Program Files\App\app.exe",0"#), r"C:\Program Files\App\app.exe");
        assert_eq!(icon_path(r"C:\Program Files\App\app.ico"), r"C:\Program Files\App\app.ico");
        assert_eq!(icon_path(r"C:\App, Inc\app.exe,-101"), r"C:\App, Inc\app.exe");
        assert_eq!(install_date("20231105").as_deref(), Some("2023-11-05"));
        for bad in ["2023115", "20231305", "11/05/2023", ""] {
            assert_eq!(install_date(bad), None, "{bad}");
        }
        assert!(generic_exe("unins000.exe") && generic_exe("Uninstall Contoso.exe") && generic_exe("updater.exe"));
        assert!(!generic_exe("contoso.exe"));
    }

    #[test]
    fn lists_installed_apps_read_only() {
        let places = Places::read();
        assert!(!places.program_files.is_empty());
        let apps = desktop_apps(false, Duration::ZERO, &places).expect("the Uninstall keys are readable by standard users");
        for app in &apps {
            assert!(!app.name.is_empty());
            assert!(matches!(app.id, AppId::Desktop { .. }));
        }
        assert!(!places.usable_location(&places.program_files[0]));
        assert!(places.usable_location(&format!(r"{}\Contoso", places.program_files[0])));
    }
}
