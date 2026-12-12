//! M7 Definition of Done: the trust gate rejects a wrong hardware ID, wrong build, wrong
//! architecture, bad signature, hash mismatch, unreachable source and an interrupted
//! download, and approves only a package that passes every check.

use fp_drivers::gate::{
    allowed_sources, check_listing, check_package, DeviceFacts, Fetch, Listing, Package, Signature, Verdict,
};
use fp_drivers::inf::{self, Arch, Host};
use fp_model::{DriverSource, TrustCheck};

const WHQL: &str = "Microsoft Windows Hardware Compatibility Publisher";
const HWID: &str = r"PCI\VEN_8086&DEV_9DF0&SUBSYS_00348086";

fn inf_text(manufacturer: &str, models_section: &str, ids: &str, driver_ver: &str) -> String {
    format!(
        r#"; Contoso Wi-Fi
[Version]
Signature   = "$WINDOWS NT$"
Class       = Net
Provider    = %Contoso%
CatalogFile = contoso.cat
DriverVer   = {driver_ver}

[Manufacturer]
%Contoso% = {manufacturer}

[{models_section}]
%Wifi.Desc% = Wifi_Install, {ids}

[Strings]
Contoso   = "Contoso Ltd."
Wifi.Desc = "Contoso Wireless"
"#
    )
}

fn good_inf() -> String {
    inf_text("Contoso, NTamd64.10.0...19041", "Contoso.NTamd64.10.0...19041", r"PCI\VEN_8086&DEV_9DF0&SUBSYS_00348086, PCI\VEN_8086&DEV_9DF0", "05/12/2024,23.40.0.4")
}

fn host() -> Host {
    Host { arch: Arch::Amd64, major: 10, minor: 0, build: 22631, product_type: 1 }
}

fn device() -> DeviceFacts {
    DeviceFacts {
        ids: vec![HWID.into(), r"PCI\VEN_8086&DEV_9DF0".into(), r"PCI\CC_028000".into()],
        version: Some("22.200.0.6".into()),
        date: Some("2023-02-01".into()),
    }
}

fn listing() -> Listing {
    Listing { source: DriverSource::WindowsUpdate, hardware_id: HWID.into(), version: Some("23.40.0.4".into()), date: Some("2024-05-12".into()) }
}

fn package(text: &str) -> Package {
    Package {
        inf_name: "contoso.inf".into(),
        inf: inf::parse(text),
        catalog: Some("contoso.cat".into()),
        signature: Signature::Valid { signer: WHQL.into() },
        files: 3,
        unmatched: Vec::new(),
    }
}

fn judge(fetch: Fetch, pkg: Option<&Package>) -> Verdict {
    check_package(&allowed_sources(), &listing(), &device(), &host(), &fetch, pkg)
}

fn rejected_by(v: &Verdict) -> TrustCheck {
    assert!(v.approved.is_none(), "must not be approved: {v:?}");
    v.rejection().expect("a failed line").check
}

#[test]
fn a_package_that_passes_every_check_is_approved() {
    let v = judge(Fetch::Complete, Some(&package(&good_inf())));
    assert!(v.lines.iter().all(|l| l.passed == Some(true)), "{:#?}", v.lines);
    assert_eq!(v.lines.len(), TrustCheck::ALL.len());
    let facts = v.approved.expect("approved").facts().clone();
    assert_eq!((facts.version.as_str(), facts.date.as_str(), facts.signer.as_str()), ("23.40.0.4", "2024-05-12", WHQL));
}

#[test]
fn rejects_a_wrong_hardware_id() {
    let text = inf_text("Contoso, NTamd64.10.0...19041", "Contoso.NTamd64.10.0...19041", r"PCI\VEN_8086&DEV_2723", "05/12/2024,23.40.0.4");
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&package(&text)))), TrustCheck::HardwareId);
    let mut wrong_listing = listing();
    wrong_listing.hardware_id = r"USB\VID_0BDA&PID_8179".into();
    let lines = check_listing(&allowed_sources(), &wrong_listing, &device());
    assert_eq!(lines.iter().find(|l| l.passed == Some(false)).map(|l| l.check), Some(TrustCheck::HardwareId));
}

#[test]
fn rejects_a_wrong_build() {
    let text = inf_text("Contoso, NTamd64.10.0...26100", "Contoso.NTamd64.10.0...26100", HWID, "05/12/2024,23.40.0.4");
    let v = judge(Fetch::Complete, Some(&package(&text)));
    assert_eq!(rejected_by(&v), TrustCheck::OsBuild);
    assert!(v.rejection().unwrap().detail.contains("26100") && v.rejection().unwrap().detail.contains("22631"));
    let server_only = inf_text("Contoso, NTamd64.10.0.3", "Contoso.NTamd64.10.0.3", HWID, "05/12/2024,23.40.0.4");
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&package(&server_only)))), TrustCheck::OsBuild, "server-only on a desktop");
}

#[test]
fn rejects_a_wrong_architecture() {
    for (manufacturer, section) in [("Contoso, NTx86", "Contoso.NTx86"), ("Contoso, NTarm64", "Contoso.NTarm64"), ("Contoso", "Contoso")] {
        let text = inf_text(manufacturer, section, HWID, "05/12/2024,23.40.0.4");
        let v = judge(Fetch::Complete, Some(&package(&text)));
        assert_eq!(v.lines.iter().find(|l| l.check == TrustCheck::Architecture).unwrap().passed, Some(false), "{manufacturer}");
        assert!(v.approved.is_none());
    }
}

#[test]
fn rejects_a_bad_signature() {
    let mut pkg = package(&good_inf());
    pkg.signature = Signature::Invalid("the signature doesn't match the file (0x80096010)".into());
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&pkg))), TrustCheck::Signature);
    pkg.signature = Signature::Valid { signer: "Contoso Code Signing".into() };
    let v = judge(Fetch::Complete, Some(&pkg));
    assert_eq!(rejected_by(&v), TrustCheck::Signature);
    assert!(v.rejection().unwrap().detail.contains("Contoso Code Signing"));
}

#[test]
fn rejects_a_hash_mismatch() {
    let mut pkg = package(&good_inf());
    pkg.unmatched = vec!["contoso.sys".into()];
    let v = judge(Fetch::Complete, Some(&pkg));
    assert_eq!(rejected_by(&v), TrustCheck::PackageHash);
    assert!(v.rejection().unwrap().detail.contains("contoso.sys"));
    pkg.unmatched.clear();
    pkg.catalog = None;
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&pkg))), TrustCheck::PackageHash, "no catalog at all");
}

#[test]
fn rejects_an_unreachable_source() {
    let v = judge(Fetch::Unreachable("0x8024402C".into()), None);
    assert_eq!(rejected_by(&v), TrustCheck::Transport);
    assert!(v.lines[2..].iter().all(|l| l.passed.is_none()), "nothing else is claimed without a package");
}

#[test]
fn rejects_an_interrupted_download() {
    // Even with files on disk, an incomplete download is never checked further.
    let v = judge(Fetch::Interrupted("the connection dropped at 41%".into()), Some(&package(&good_inf())));
    assert_eq!(rejected_by(&v), TrustCheck::Transport);
    assert!(v.lines[2..].iter().all(|l| l.passed.is_none()));
}

#[test]
fn rejects_an_older_or_equal_version_and_an_unlisted_source() {
    let same = inf_text("Contoso, NTamd64.10.0...19041", "Contoso.NTamd64.10.0...19041", HWID, "02/01/2023,22.200.0.6");
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&package(&same)))), TrustCheck::Newer);
    let older_date = inf_text("Contoso, NTamd64.10.0...19041", "Contoso.NTamd64.10.0...19041", HWID, "01/01/2022,23.0.0.1");
    assert_eq!(rejected_by(&judge(Fetch::Complete, Some(&package(&older_date)))), TrustCheck::Newer);
    let mut l = listing();
    l.source = DriverSource::Registry { name: "Contoso drivers".into() };
    let v = check_package(&allowed_sources(), &l, &device(), &host(), &Fetch::Complete, Some(&package(&good_inf())));
    assert_eq!(rejected_by(&v), TrustCheck::Source);
}

#[test]
fn a_listing_leaves_package_checks_open_and_rejects_an_older_date() {
    let lines = check_listing(&allowed_sources(), &listing(), &device());
    assert_eq!(lines.len(), TrustCheck::ALL.len());
    for c in [TrustCheck::Transport, TrustCheck::Architecture, TrustCheck::OsBuild, TrustCheck::PackageHash, TrustCheck::Signature] {
        assert_eq!(lines.iter().find(|l| l.check == c).unwrap().passed, None, "{c:?}");
    }
    let mut old = listing();
    (old.version, old.date) = (None, Some("2022-01-01".into()));
    let lines = check_listing(&allowed_sources(), &old, &device());
    assert_eq!(lines.iter().find(|l| l.check == TrustCheck::Newer).unwrap().passed, Some(false));
}
