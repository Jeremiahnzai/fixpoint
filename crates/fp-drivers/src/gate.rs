//! The trust gate (spec §6.6, H4). A driver is installable only if every check passes:
//! the source is on the allowlist, it arrived completely over a verified channel, it's
//! made for this device, this processor architecture and this Windows build, it's newer
//! than what's installed, every file matches the signed catalog, and the catalog's
//! signature is valid from the expected publisher. Any failure rejects it with the reason.
//!
//! [`Approved`] can only be made by [`check_package`] when all eight lines passed, and
//! installing needs one (the same pattern as `Verified` in fp-repair).

use fp_model::{DriverSource, GateLine, PackageFacts, TrustCheck};

use crate::inf::{Host, Inf};
use crate::version::Version;

/// Catalog signers accepted for drivers from Windows Update: the Windows Hardware
/// Compatibility Program (WHQL and attestation) and Windows itself.
pub const DRIVER_PUBLISHERS: [&str; 2] = ["Microsoft Windows Hardware Compatibility Publisher", "Microsoft Windows"];

/// The sources this build may use. OEM registry entries would be added here once the
/// signed, reviewed registry exists (§6.6); there are none in v1.
pub fn allowed_sources() -> Vec<DriverSource> {
    vec![DriverSource::WindowsUpdate, DriverSource::OrganisationServer]
}

/// The device a candidate is for, as the OS reports it now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceFacts {
    /// Hardware IDs, then compatible IDs, in any case.
    pub ids: Vec<String>,
    pub version: Option<String>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
}

impl DeviceFacts {
    fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|d| d.eq_ignore_ascii_case(id))
    }
}

/// What the source says about a candidate before it's downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub source: DriverSource,
    pub hardware_id: String,
    pub version: Option<String>,
    pub date: Option<String>,
}

/// How the download went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    /// Every byte arrived and the source's own integrity checks passed.
    Complete,
    /// The source couldn't be reached.
    Unreachable(String),
    /// The download started but didn't finish (cancelled, connection lost, short file).
    Interrupted(String),
}

/// The catalog's Authenticode check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signature {
    Valid { signer: String },
    Invalid(String),
}

/// What the downloaded package contains, gathered by the platform code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub inf_name: String,
    pub inf: Inf,
    /// The catalog named by the INF, if the package contains it.
    pub catalog: Option<String>,
    pub signature: Signature,
    pub files: u32,
    /// Files whose hash isn't in the signed catalog.
    pub unmatched: Vec<String>,
}

/// Proof that a package passed every check. Only [`check_package`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved {
    facts: PackageFacts,
}

impl Approved {
    pub fn facts(&self) -> &PackageFacts {
        &self.facts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub lines: Vec<GateLine>,
    pub approved: Option<Approved>,
}

impl Verdict {
    /// The first check that failed.
    pub fn rejection(&self) -> Option<&GateLine> {
        self.lines.iter().find(|l| l.passed == Some(false))
    }
}

fn line(check: TrustCheck, passed: Option<bool>, detail: impl Into<String>) -> GateLine {
    GateLine { check, passed, detail: detail.into() }
}

fn pass(check: TrustCheck, detail: impl Into<String>) -> GateLine {
    line(check, Some(true), detail)
}

fn fail(check: TrustCheck, detail: impl Into<String>) -> GateLine {
    line(check, Some(false), detail)
}

/// A hardware ID cut after vendor and device (`pci\ven_8086&dev_9df0…`), for display.
pub fn short_id(id: &str) -> String {
    let parts: Vec<&str> = id.split('&').collect();
    if parts.len() > 2 {
        format!("{}…", parts[..2].join("&"))
    } else {
        id.to_owned()
    }
}

fn source_line(allowed: &[DriverSource], source: &DriverSource) -> GateLine {
    if allowed.contains(source) {
        pass(TrustCheck::Source, format!("{} is an official source", source.label()))
    } else {
        fail(TrustCheck::Source, format!("{} isn't on FixPoint's list of official sources", source.label()))
    }
}

/// Is `version` (dated `date`) newer than the installed driver? Both must agree: a higher
/// version with an older date is treated as not newer.
fn newer(version: Option<&str>, date: Option<&str>, device: &DeviceFacts) -> Option<(bool, String)> {
    let Some(offered) = version.and_then(Version::parse) else {
        return match (date, device.date.as_deref()) {
            (Some(d), Some(i)) if d <= i => Some((false, format!("Dated {d}, not newer than the installed driver ({i})"))),
            _ => None,
        };
    };
    let Some(installed) = device.version.as_deref() else {
        return Some((true, format!("Version {offered}; no driver is installed now")));
    };
    let Some(current) = Version::parse(installed) else {
        return Some((false, format!("The installed driver's version ({installed}) couldn't be read, so FixPoint can't tell which is newer")));
    };
    if offered <= current {
        return Some((false, format!("Version {offered} isn't newer than the installed {current}")));
    }
    if let (Some(d), Some(i)) = (date, device.date.as_deref()) {
        if d < i {
            return Some((false, format!("Version {offered} is higher, but it's dated {d}, older than the installed driver ({i})")));
        }
    }
    Some((true, format!("Version {offered} replaces {current}")))
}

/// Checks on the source's listing, before anything is downloaded. Package checks are left
/// unchecked (`passed: None`).
pub fn check_listing(allowed: &[DriverSource], listing: &Listing, device: &DeviceFacts) -> Vec<GateLine> {
    let later = "Checked after the download";
    let mut lines = vec![source_line(allowed, &listing.source), line(TrustCheck::Transport, None, later)];
    lines.push(if device.has(&listing.hardware_id) {
        pass(TrustCheck::HardwareId, format!("Listed for {}", short_id(&listing.hardware_id)))
    } else {
        fail(TrustCheck::HardwareId, "The listing's hardware ID isn't one of this device's")
    });
    lines.push(line(TrustCheck::Architecture, None, later));
    lines.push(line(TrustCheck::OsBuild, None, later));
    lines.push(match newer(listing.version.as_deref(), listing.date.as_deref(), device) {
        Some((ok, why)) => line(TrustCheck::Newer, Some(ok), why),
        None => line(TrustCheck::Newer, None, "Checked against the package's own version after the download"),
    });
    lines.push(line(TrustCheck::PackageHash, None, later));
    lines.push(line(TrustCheck::Signature, None, later));
    lines
}

/// Every check, on the downloaded package.
pub fn check_package(
    allowed: &[DriverSource],
    listing: &Listing,
    device: &DeviceFacts,
    host: &Host,
    fetch: &Fetch,
    package: Option<&Package>,
) -> Verdict {
    let mut lines = vec![source_line(allowed, &listing.source)];
    lines.push(match fetch {
        Fetch::Complete => pass(TrustCheck::Transport, format!("Downloaded completely by {}, which checks the file's hash against its signed update data", listing.source.label())),
        Fetch::Unreachable(why) => fail(TrustCheck::Transport, format!("{} couldn't be reached: {why}", listing.source.label())),
        Fetch::Interrupted(why) => fail(TrustCheck::Transport, format!("The download didn't finish: {why}")),
    });
    let pkg = match (fetch, package) {
        (Fetch::Complete, Some(p)) => p,
        _ => {
            for c in &TrustCheck::ALL[2..] {
                lines.push(line(*c, None, "Not checked: there's no complete package"));
            }
            return Verdict { lines, approved: None };
        }
    };
    let arch = host.arch;
    let fits_arch: Vec<_> = pkg.inf.models.iter().filter(|m| m.decoration.fits_arch(arch)).collect();
    let matched = pkg.inf.ids_for(arch).find(|id| device.has(id)).map(str::to_owned);
    lines.push(match (&matched, device.has(&listing.hardware_id)) {
        (Some(id), true) => pass(TrustCheck::HardwareId, format!("{} lists {}", pkg.inf_name, short_id(id))),
        (None, _) => fail(TrustCheck::HardwareId, format!("{} doesn't list any of this device's hardware IDs", pkg.inf_name)),
        (Some(_), false) => fail(TrustCheck::HardwareId, "The listing's hardware ID isn't one of this device's"),
    });
    if fits_arch.is_empty() {
        let has: Vec<&str> = pkg.inf.models.iter().map(|m| m.decoration.arch.map_or("x86 (32-bit)", |a| a.label())).collect();
        let has = if has.is_empty() { "none".to_owned() } else { has.join(", ") };
        lines.push(fail(TrustCheck::Architecture, format!("No section for {} processors (the package has: {has})", arch.label())));
        lines.push(line(TrustCheck::OsBuild, None, "Not checked: wrong processor type"));
    } else {
        lines.push(pass(TrustCheck::Architecture, format!("Has a section for {} processors", arch.label())));
        lines.push(if fits_arch.iter().any(|m| m.decoration.fits_os(host)) {
            pass(TrustCheck::OsBuild, format!("Supports Windows {}.{} build {}", host.major, host.minor, host.build))
        } else {
            let needs = fits_arch.iter().map(|m| m.decoration.requirement()).collect::<Vec<_>>().join(" or ");
            fail(TrustCheck::OsBuild, format!("Needs {needs}; this PC runs Windows {}.{} build {}", host.major, host.minor, host.build))
        });
    }
    lines.push(match (pkg.inf.date.as_deref(), newer(pkg.inf.version.as_deref(), pkg.inf.date.as_deref(), device)) {
        (None, _) => fail(TrustCheck::Newer, "The package doesn't state its driver date"),
        (Some(_), Some((ok, why))) => line(TrustCheck::Newer, Some(ok), why),
        (Some(_), None) => fail(TrustCheck::Newer, "The package doesn't state a valid version"),
    });
    lines.push(match (&pkg.catalog, pkg.unmatched.first()) {
        (None, _) => fail(TrustCheck::PackageHash, "The package has no catalog file, so its files can't be checked"),
        (Some(_), Some(f)) => fail(TrustCheck::PackageHash, format!("{f} doesn't match the signed catalog (changed or not covered)")),
        (Some(cat), None) => pass(TrustCheck::PackageHash, format!("All {} files match {cat}", pkg.files)),
    });
    let signer = match &pkg.signature {
        Signature::Valid { signer } if DRIVER_PUBLISHERS.iter().any(|p| p.eq_ignore_ascii_case(signer)) => {
            lines.push(pass(TrustCheck::Signature, format!("Signed by {signer}")));
            Some(signer.clone())
        }
        Signature::Valid { signer } => {
            lines.push(fail(TrustCheck::Signature, format!("Signed by {signer}, not by Microsoft's driver publisher")));
            None
        }
        Signature::Invalid(why) => {
            lines.push(fail(TrustCheck::Signature, format!("The catalog's signature isn't valid: {why}")));
            None
        }
    };
    let all_passed = lines.iter().all(|l| l.passed == Some(true));
    let approved = match (all_passed, signer, &pkg.inf.version, &pkg.inf.date) {
        (true, Some(signer), Some(version), Some(date)) => Some(Approved {
            facts: PackageFacts { inf: pkg.inf_name.clone(), version: version.clone(), date: date.clone(), signer, files: pkg.files },
        }),
        _ => None,
    };
    Verdict { lines, approved }
}
