//! The package checks on real, signed driver packages: copies of third-party packages from
//! this PC's driver store (read only; nothing is installed). A copy passes every check; a
//! changed file, an extra file and a damaged catalog are each rejected.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};

use fp_drivers::gate::{check_package, DeviceFacts, Fetch, Listing, Package, Signature, Verdict, DRIVER_PUBLISHERS};
use fp_drivers::inf::{decode, parse, Host};
use fp_drivers::windows::{host, package, trust};
use fp_model::{DriverSource, TrustCheck};

const MAX_PACKAGE_BYTES: u64 = 8 * 1024 * 1024;

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|it| it.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default()
}

fn ext_is(p: &Path, ext: &str) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// A store folder worth trying: flat, small, one INF, its own catalog and a non-INF file.
fn usable(dir: &Path) -> Option<(PathBuf, String)> {
    let entries: Vec<_> = fs::read_dir(dir).ok()?.flatten().collect();
    if entries.iter().any(|e| e.path().is_dir()) {
        return None;
    }
    let files = files_in(dir);
    let size: u64 = files.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
    let infs: Vec<_> = files.iter().filter(|p| ext_is(p, "inf")).collect();
    let has_payload = files.iter().any(|p| !ext_is(p, "inf") && !ext_is(p, "cat") && !ext_is(p, "pnf"));
    if size > MAX_PACKAGE_BYTES || infs.len() != 1 || !has_payload {
        return None;
    }
    let inf = parse(&decode(&fs::read(infs[0]).ok()?));
    let cat = inf.catalog_for(host::current().ok()?.arch)?.to_owned();
    files.iter().any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&cat))).then(|| (infs[0].clone(), cat))
}

fn copy_without_pnf(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for f in files_in(from).into_iter().filter(|p| !ext_is(p, "pnf")) {
        fs::copy(&f, to.join(f.file_name().unwrap())).unwrap();
    }
}

fn facts_for(pkg: &Package, host: &Host) -> (DeviceFacts, Listing) {
    let id = pkg.inf.ids_for(host.arch).next().expect("an ID for this architecture").to_owned();
    let device = DeviceFacts { ids: vec![id.clone()], version: Some("0.0.0.1".into()), date: Some("1990-01-01".into()) };
    let listing = Listing { source: DriverSource::WindowsUpdate, hardware_id: id, version: pkg.inf.version.clone(), date: pkg.inf.date.clone() };
    (device, listing)
}

fn verdict_for(dir: &Path, host: &Host) -> Verdict {
    let pkg = package::inspect(dir, &DeviceFacts::default(), host, None).expect("inspect");
    let (device, listing) = facts_for(&pkg, host);
    let pkg = package::inspect(dir, &device, host, None).expect("inspect");
    check_package(&[DriverSource::WindowsUpdate], &listing, &device, host, &Fetch::Complete, Some(&pkg))
}

fn line(v: &Verdict, check: TrustCheck) -> (Option<bool>, String) {
    let l = v.lines.iter().find(|l| l.check == check).unwrap();
    (l.passed, l.detail.clone())
}

/// Finds a store package that passes every check as a copy; returns (copy, catalog name).
fn approved_copy(host: &Host, scratch: &Path) -> (PathBuf, String) {
    let store = Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join(r"System32\DriverStore\FileRepository");
    let mut seen = Vec::new();
    for (i, dir) in fs::read_dir(&store).expect("driver store").flatten().map(|e| e.path()).enumerate() {
        if i > 2_000 || seen.len() >= 40 {
            break;
        }
        let Some((_, cat)) = usable(&dir) else { continue };
        if !matches!(trust::catalog_signature(&dir.join(&cat)), Signature::Valid { ref signer } if DRIVER_PUBLISHERS.iter().any(|p| p.eq_ignore_ascii_case(signer))) {
            continue;
        }
        let copy = scratch.join(format!("p{i}"));
        copy_without_pnf(&dir, &copy);
        let v = verdict_for(&copy, host);
        if v.approved.is_some() {
            eprintln!("using {}", dir.display());
            return (copy, cat);
        }
        seen.push(format!("{}: {:?}", dir.display(), v.rejection()));
        let _ = fs::remove_dir_all(&copy);
    }
    panic!("no store package passed as a copy; tried:\n{}", seen.join("\n"));
}

#[test]
fn a_copied_store_package_passes_and_tampering_is_rejected() {
    let host = host::current().expect("host facts");
    let scratch = Scratch(std::env::temp_dir().join(format!("fp-drivers-test-{}", std::process::id())));
    let (copy, cat) = approved_copy(&host, &scratch.0);

    let v = verdict_for(&copy, &host);
    assert!(v.lines.iter().all(|l| l.passed == Some(true)), "{:#?}", v.lines);
    assert!(line(&v, TrustCheck::Signature).1.starts_with("Signed by"));

    // A changed file: no longer matches its catalog hash.
    let payload = files_in(&copy).into_iter().find(|p| !ext_is(p, "inf") && !ext_is(p, "cat")).unwrap();
    let original = fs::read(&payload).unwrap();
    let mut changed = original.clone();
    changed.push(0);
    fs::write(&payload, &changed).unwrap();
    let v = verdict_for(&copy, &host);
    let (passed, detail) = line(&v, TrustCheck::PackageHash);
    assert_eq!(passed, Some(false), "{detail}");
    assert!(detail.contains(&*payload.file_name().unwrap().to_string_lossy()), "{detail}");
    assert!(v.approved.is_none());
    fs::write(&payload, &original).unwrap();

    // An extra file the catalog doesn't cover.
    let extra = copy.join("extra.dll");
    fs::write(&extra, b"MZ not in the catalog").unwrap();
    let v = verdict_for(&copy, &host);
    assert_eq!(line(&v, TrustCheck::PackageHash).0, Some(false));
    assert!(v.approved.is_none());
    fs::remove_file(&extra).unwrap();
    assert!(verdict_for(&copy, &host).approved.is_some(), "restoring the files restores approval");

    // A damaged catalog: its signature no longer verifies.
    let cat_path = copy.join(&cat);
    let mut bytes = fs::read(&cat_path).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    bytes[mid + 1] ^= 0xFF;
    fs::write(&cat_path, &bytes).unwrap();
    let v = verdict_for(&copy, &host);
    let (passed, detail) = line(&v, TrustCheck::Signature);
    assert_eq!(passed, Some(false), "{detail}");
    assert!(v.approved.is_none());
}

#[test]
fn a_package_for_a_different_device_is_rejected() {
    let host = host::current().expect("host facts");
    let scratch = Scratch(std::env::temp_dir().join(format!("fp-drivers-test-dev-{}", std::process::id())));
    let (copy, _) = approved_copy(&host, &scratch.0);
    let pkg = package::inspect(&copy, &DeviceFacts::default(), &host, None).unwrap();
    let (_, listing) = facts_for(&pkg, &host);
    let other = DeviceFacts { ids: vec![r"PCI\VEN_FFFF&DEV_FFFF".into()], version: Some("0.0.0.1".into()), date: Some("1990-01-01".into()) };
    let v = check_package(&[DriverSource::WindowsUpdate], &listing, &other, &host, &Fetch::Complete, Some(&pkg));
    assert_eq!(line(&v, TrustCheck::HardwareId).0, Some(false));
    assert!(v.approved.is_none());
}
