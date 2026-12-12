//! Driver actions (M7, H4): download and check, install, remove.
//!
//! Windows Update downloads the package (it checks the file against its signed update
//! data). The helper copies it into a staging folder that only SYSTEM and administrators
//! can write, and runs the whole trust gate on that copy: device, processor, Windows
//! build, newer version, every file against the signed catalog, and the catalog's
//! signature and publisher. Installing reads the device again and repeats every package
//! check on the same folder before `pnputil` sees it.

use fp_drivers::gate::{self, Fetch, Listing, Verdict};
use fp_drivers::inf::Host;
use fp_drivers::version::{version_from_title, Version};
use fp_drivers::windows::{devnode, host, package, staging, wua};
use fp_drivers::SourceError;
use fp_model::helper::{is_published_inf, HelperEvent};
use fp_model::DriverSource;

use super::{done, exec};
use crate::events;

fn emit_gate(v: &Verdict) {
    for l in &v.lines {
        events::emit(&HelperEvent::Gate { check: l.check.slug().into(), passed: l.passed, detail: l.detail.clone() });
    }
}

fn first_failure(v: &Verdict) -> String {
    v.rejection().map_or_else(|| "the package didn't pass every check".into(), |l| l.detail.clone())
}

fn device_and_host(instance: &str) -> Result<(devnode::Node, Host), String> {
    Ok((devnode::read(instance)?, host::current()?))
}

/// Copies the downloaded package into a new staging folder and runs every check on it.
fn stage_and_check(d: &wua::Downloaded, node: &devnode::Node, host: &Host) -> HelperEvent {
    events::step("check");
    let listing = Listing {
        source: DriverSource::WindowsUpdate,
        hardware_id: d.hardware_id.clone(),
        version: version_from_title(&d.title),
        date: d.date.clone(),
    };
    let (name, dir) = match staging::create() {
        Ok(x) => x,
        Err(e) => return done(false, e, false),
    };
    let checked = d.copy_to(&dir).and_then(|()| package::inspect(&dir, &node.facts, host, None));
    let pkg = match checked {
        Ok(p) => p,
        Err(e) => {
            staging::remove(&name);
            return done(false, e, false);
        }
    };
    let v = gate::check_package(&gate::allowed_sources(), &listing, &node.facts, host, &Fetch::Complete, Some(&pkg));
    emit_gate(&v);
    let Some(approved) = &v.approved else {
        staging::remove(&name);
        return done(false, format!("Rejected: {}", first_failure(&v)), false);
    };
    let f = approved.facts();
    events::emit(&HelperEvent::Staged {
        staging: name,
        inf: f.inf.clone(),
        version: f.version.clone(),
        date: f.date.clone(),
        signer: f.signer.clone(),
        files: f.files,
    });
    done(true, format!("Every check passed: {} files, signed by {}.", f.files, f.signer), false)
}

/// `download-driver`: download through Windows Update, stage and check. Installs nothing.
pub fn download(update_id: &str, instance: &str) -> HelperEvent {
    staging::prune();
    let (node, host) = match device_and_host(instance) {
        Ok(x) => x,
        Err(e) => return done(false, e, false),
    };
    events::step("download");
    let mut on_bytes = |got: f64, total: Option<f64>| events::emit(&HelperEvent::Bytes { done: got, total });
    match wua::download(update_id, &mut on_bytes, |d| stage_and_check(d, &node, &host)) {
        Ok(ev) => ev,
        Err(e) => {
            let fetch = match &e {
                SourceError::Unreachable(m) => Fetch::Unreachable(m.clone()),
                SourceError::Interrupted(m) | SourceError::Failed(m) => Fetch::Interrupted(m.clone()),
            };
            let listing = Listing { source: DriverSource::WindowsUpdate, hardware_id: String::new(), version: None, date: None };
            let v = gate::check_package(&gate::allowed_sources(), &listing, &node.facts, &host, &fetch, None);
            emit_gate(&v);
            done(false, format!("Rejected: {}", first_failure(&v)), false)
        }
    }
}

/// The driver store name (`oemNN.inf`) in a line of `pnputil` output. The labels are
/// translated; the name isn't.
fn published_name(line: &str) -> Option<String> {
    line.split(|c: char| c.is_whitespace() || c == ':' || c == ',')
        .map(|w| w.trim_end_matches('.'))
        .find(|w| is_published_inf(w))
        .map(str::to_ascii_lowercase)
}

/// `install-driver`: check the staged package again, then add and install it.
pub fn install(staging_name: &str, instance: &str, inf: &str, version: &str) -> HelperEvent {
    events::step("recheck");
    let dir = match staging::open(staging_name) {
        Ok(d) => d,
        Err(e) => return done(false, e, false),
    };
    let checked = device_and_host(instance).and_then(|(node, host)| {
        let pkg = package::inspect(&dir, &node.facts, &host, Some(inf))?;
        if pkg.inf_name != inf || pkg.inf.version.as_deref().and_then(Version::parse) != Version::parse(version) {
            return Err("The staged package isn't the one that was checked, so it wasn't installed.".into());
        }
        let id = pkg.inf.ids_for(host.arch).find(|id| node.facts.ids.iter().any(|d| d.eq_ignore_ascii_case(id))).unwrap_or_default().to_owned();
        let listing = Listing { source: DriverSource::WindowsUpdate, hardware_id: id, version: pkg.inf.version.clone(), date: pkg.inf.date.clone() };
        Ok(gate::check_package(&gate::allowed_sources(), &listing, &node.facts, &host, &Fetch::Complete, Some(&pkg)))
    });
    let v = match checked {
        Ok(v) => v,
        Err(e) => {
            staging::remove(staging_name);
            return done(false, e, false);
        }
    };
    emit_gate(&v);
    if v.approved.is_none() {
        staging::remove(staging_name);
        return done(false, format!("The package failed a check just before installing, so nothing changed: {}", first_failure(&v)), false);
    }
    let path = match package::inf_path(&dir, inf) {
        Ok(p) => p,
        Err(e) => return done(false, e, false),
    };
    events::step("act");
    let mut published = None;
    let path = path.to_string_lossy().into_owned();
    let code = exec::run_streamed("pnputil.exe", &["/add-driver", path.as_str(), "/install"], |line| {
        if published.is_none() {
            published = published_name(line);
        }
    });
    staging::remove(staging_name);
    let added = |restart: bool, text: &str| {
        if let Some(p) = &published {
            events::emit(&HelperEvent::Published { inf: p.clone() });
        }
        done(true, text, restart)
    };
    match code {
        Ok(0) => added(false, "Windows installed the driver."),
        Ok(3010) => added(true, "Windows installed the driver; it finishes after a restart."),
        // ERROR_NO_MORE_ITEMS: added to the store, but no device switched to it.
        Ok(259) => {
            if let Some(p) = &published {
                let _ = exec::run_quiet("pnputil.exe", &["/delete-driver", p.as_str()]);
            }
            done(false, "Windows kept the current driver because it ranks it as a better match, so nothing changed.", false)
        }
        Ok(c) => done(false, format!("Windows couldn't install the driver (pnputil exit code {c})."), false),
        Err(e) => done(false, e, false),
    }
}

/// `remove-driver`: remove a package FixPoint installed; Windows goes back to the best
/// remaining driver.
pub fn remove(inf: &str) -> HelperEvent {
    events::step("act");
    match exec::run_quiet("pnputil.exe", &["/delete-driver", inf, "/uninstall"]) {
        Ok(0) => done(true, "Windows removed the driver package and switched the device back to the previous driver.", false),
        Ok(3010) => done(true, "Windows removed the driver package; it finishes after a restart.", true),
        Ok(c) => done(false, format!("Windows couldn't remove the driver package (pnputil exit code {c})."), false),
        Err(e) => done(false, e, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_published_name_in_any_language() {
        assert_eq!(published_name("Published Name:         oem12.inf"), Some("oem12.inf".into()));
        assert_eq!(published_name("Nom publié :  OEM7.INF."), Some("oem7.inf".into()));
        assert_eq!(published_name("Adding driver package: contoso.inf"), None);
        assert_eq!(published_name("oem.inf oem123456.inf"), None);
    }
}
