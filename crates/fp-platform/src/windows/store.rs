//! Microsoft Store apps installed for this user, through the OS package manager
//! (`Windows.Management.Deployment.PackageManager`). Frameworks, resource packages and
//! packages signed as part of Windows are left out. Removing one needs no administrator
//! rights and affects only this user.

use std::path::Path;

use fp_model::{AppIconSource, AppSize, LocalDate, SizeSource, UninstallSupport};
use windows::core::HSTRING;
use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{PackageManager, PackageTypes};

use crate::cleanup::{AppId, RawApp};
use crate::files;

/// 100 ns ticks between 1601-01-01 and 1970-01-01.
const EPOCH_DIFF_S: f64 = 11_644_473_600.0;
/// Logos are inlined only when they're this small.
const MAX_LOGO: u64 = 48 * 1024;

fn manager() -> Result<PackageManager, String> {
    PackageManager::new().map_err(|e| format!("The Store app list couldn't be opened: {}", e.message()))
}

/// Unresolved resource names (`ms-resource:…`) aren't something to show.
fn readable(s: Option<HSTRING>) -> Option<String> {
    s.map(|h| h.to_string().trim().to_owned()).filter(|t| !t.is_empty() && !t.starts_with("ms-resource:"))
}

/// `file:///C:/Program%20Files/…/StoreLogo.png` → a `data:` URL, if small enough.
fn logo(p: &Package) -> Option<AppIconSource> {
    let uri = p.Logo().ok()?.AbsoluteUri().ok()?.to_string();
    let path = uri.strip_prefix("file:///")?.replace("%20", " ").replace('/', "\\");
    if !path.to_lowercase().ends_with(".png") {
        return None;
    }
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > MAX_LOGO {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    Some(AppIconSource::Image { url: format!("data:image/png;base64,{}", crate::encode::base64(&bytes)) })
}

fn date_of(p: &Package) -> Option<String> {
    let ticks = p.InstalledDate().ok()?.UniversalTime;
    let unix = ticks as f64 / 1e7 - EPOCH_DIFF_S;
    (unix > 0.0).then(|| LocalDate::from_days((unix / 86_400.0).floor() as i64).to_string())
}

fn read(p: &Package, measure: bool) -> Option<RawApp> {
    if p.IsFramework().unwrap_or(true) || p.IsResourcePackage().unwrap_or(true) || p.IsStub().unwrap_or(false) {
        return None;
    }
    match p.SignatureKind() {
        Ok(kind) if kind != PackageSignatureKind::System => {}
        _ => return None,
    }
    let id = p.Id().ok()?;
    let full_name = id.FullName().ok()?.to_string();
    let family = id.FamilyName().ok()?.to_string();
    let name = readable(p.DisplayName().ok()).or_else(|| readable(id.Name().ok()))?;
    let version = id.Version().ok().map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision));
    let path = p.InstalledPath().ok().map(|h| h.to_string()).filter(|s| !s.is_empty());
    let size = path.as_deref().filter(|_| measure).and_then(|dir| {
        let w = files::folder_size(Path::new(dir), 50_000);
        (w.complete && w.files > 0).then_some(AppSize { bytes: w.bytes, source: SizeSource::Measured })
    });
    Some(RawApp {
        id: AppId::Store { full_name },
        name,
        publisher: readable(p.PublisherDisplayName().ok()),
        version,
        install_date: date_of(p),
        size,
        icon: logo(p),
        uninstall: UninstallSupport::Supported { admin: false },
        install_location: None,
        dirs: path.map(|d| d.to_lowercase()).into_iter().collect(),
        exes: Vec::new(),
        family: Some(family.to_lowercase()),
    })
}

/// This user's Store apps. `measure` adds up each package's folder where Windows allows it.
pub(crate) fn store_apps(measure: bool) -> Result<Vec<RawApp>, String> {
    let pm = manager()?;
    let found = pm
        .FindPackagesByUserSecurityIdWithPackageTypes(&HSTRING::new(), PackageTypes::Main)
        .map_err(|e| format!("The Store app list couldn't be read: {}", e.message()))?;
    Ok(found.into_iter().filter_map(|p| read(&p, measure)).collect())
}

/// `Name_Version_Arch_Resource_PublisherId` → `Name_PublisherId`.
fn family_of(full_name: &str) -> Option<String> {
    let parts: Vec<&str> = full_name.split('_').collect();
    (parts.len() == 5).then(|| format!("{}_{}", parts[0], parts[4]))
}

/// Whether any version of the package is still installed for this user.
pub(crate) fn still_installed(full_name: &str) -> Result<bool, String> {
    let family = family_of(full_name).ok_or("That isn't a Store package name")?;
    let pm = manager()?;
    let found = pm
        .FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family.as_str()))
        .map_err(|e| format!("The Store app list couldn't be read: {}", e.message()))?;
    Ok(found.into_iter().next().is_some())
}

/// Removes the package for this user and waits for Windows to finish.
pub(crate) fn remove(full_name: &str) -> Result<(), String> {
    let pm = manager()?;
    let op = pm.RemovePackageAsync(&HSTRING::from(full_name)).map_err(|e| format!("Windows refused to remove it: {}", e.message()))?;
    let result = op.join().map_err(|e| format!("Windows couldn't remove it: {}", e.message()))?;
    let code = result.ExtendedErrorCode().map_err(|e| e.message())?;
    if code.is_ok() {
        Ok(())
    } else {
        let text = result.ErrorText().map(|t| t.to_string()).unwrap_or_default();
        Err(format!("Windows couldn't remove it (0x{:08X}). {text}", code.0 as u32).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_names() {
        assert_eq!(family_of("Microsoft.WindowsCalculator_11.2405.2.0_x64__8wekyb3d8bbwe").as_deref(), Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe"));
        assert_eq!(family_of("nonsense"), None);
    }

    #[test]
    fn lists_this_users_store_apps_read_only() {
        // Server editions and some CI images have no Store apps; the call must still succeed.
        let apps = store_apps(false).expect("the package manager answers for the current user");
        for a in &apps {
            assert!(matches!(a.id, AppId::Store { .. }) && a.family.is_some());
        }
    }
}
