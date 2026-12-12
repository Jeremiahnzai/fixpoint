//! INF parsing: the parts the trust gate relies on.

use fp_drivers::inf::{decode, parse, Arch, Decoration, Host};

const SAMPLE: &str = r#"
[Version]
Signature="$WINDOWS NT$"
Class=Bluetooth
Provider=%MfgName%            ; a comment
DriverVer=3/7/2019,3.1.0.4101
CatalogFile=generic.cat
CatalogFile.NTamd64 = contoso64.cat

[Manufacturer]
%MfgName%=Contoso,NTamd64.10.0...17763,NTx86,NTarm64

[Contoso.NTamd64.10.0...17763]
%Dev.Desc%=Install, USB\VID_8087&PID_0AAA, \
    USB\VID_8087&PID_0026
"%Dev.Quoted%"=Install, "USB\VID_8087&PID_0029"

[Contoso.NTx86]
%Dev.Desc%=Install, USB\VID_8087&PID_0A2B

[contoso.ntarm64]
%Dev.Desc%=Install, USB\VID_8087&PID_0033

[Strings]
MfgName="Contoso; Ltd."
Dev.Desc="Contoso Bluetooth"
Dev.Quoted="Quoted ""name"""
"#;

#[test]
fn reads_version_class_provider_and_catalogs() {
    let inf = parse(SAMPLE);
    assert_eq!(inf.version.as_deref(), Some("3.1.0.4101"));
    assert_eq!(inf.date.as_deref(), Some("2019-03-07"));
    assert_eq!(inf.class.as_deref(), Some("Bluetooth"));
    assert_eq!(inf.provider.as_deref(), Some("Contoso; Ltd."), "a ; inside quotes isn't a comment");
    assert_eq!(inf.catalog_for(Arch::Amd64), Some("contoso64.cat"));
    assert_eq!(inf.catalog_for(Arch::X86), Some("generic.cat"));
}

#[test]
fn models_follow_their_decorations_including_continued_lines() {
    let inf = parse(SAMPLE);
    let amd64: Vec<&str> = inf.ids_for(Arch::Amd64).collect();
    assert_eq!(amd64, [r"usb\vid_8087&pid_0aaa", r"usb\vid_8087&pid_0026", r"usb\vid_8087&pid_0029"]);
    assert_eq!(inf.ids_for(Arch::X86).collect::<Vec<_>>(), [r"usb\vid_8087&pid_0a2b"]);
    assert_eq!(inf.ids_for(Arch::Arm64).collect::<Vec<_>>(), [r"usb\vid_8087&pid_0033"], "section names are case-insensitive");
}

#[test]
fn decorations() {
    let d = Decoration::parse("NTamd64.10.0...19041").unwrap();
    assert_eq!((d.arch, d.major, d.minor, d.product_type, d.build), (Some(Arch::Amd64), Some(10), Some(0), None, Some(19041)));
    assert_eq!(Decoration::parse("NT").unwrap().arch, None);
    assert_eq!(Decoration::parse("NTamd64.6.3.0x1").unwrap().product_type, Some(1));
    assert_eq!(Decoration::parse("NTsparc"), None);
    assert_eq!(Decoration::parse("Win7"), None);
    let host = Host { arch: Arch::Amd64, major: 10, minor: 0, build: 19045, product_type: 1 };
    assert!(d.fits_arch(Arch::Amd64) && d.fits_os(&host));
    assert!(!Decoration::parse("NTamd64.10.0...22000").unwrap().fits_os(&host));
    assert!(!Decoration::parse("NT").unwrap().fits_arch(Arch::Amd64), "64-bit Windows needs a decorated section");
}

#[test]
fn decodes_utf16_with_and_without_a_bom_and_utf8() {
    let utf16: Vec<u8> = "[Version]\r\nDriverVer=01/02/2020,1.0\r\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut with_bom = vec![0xFF, 0xFE];
    with_bom.extend(&utf16);
    for bytes in [with_bom, utf16] {
        assert_eq!(parse(&decode(&bytes)).version.as_deref(), Some("1.0"));
    }
    let mut utf8 = vec![0xEF, 0xBB, 0xBF];
    utf8.extend(b"[Version]\nDriverVer=01/02/2020,2.0\n");
    assert_eq!(parse(&decode(&utf8)).date.as_deref(), Some("2020-01-02"));
}

#[test]
fn hostile_input_doesnt_panic() {
    for text in ["", "[", "]", "[Version", "%%%", "a=b=c", "[Manufacturer]\n=,,,\n%x%=%y%", "\\\n\\\n\\"] {
        let _ = parse(text);
    }
    let _ = decode(&[0xFF]);
    let _ = decode(&[0xFF, 0xFE, 0x41]);
}
