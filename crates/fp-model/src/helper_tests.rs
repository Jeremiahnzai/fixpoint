//! Tests for the helper protocol: only allowlisted actions with well-formed parameters parse.
use super::*;

#[test]
fn parses_allowlisted_actions_only() {
    let r = HelperRequest::from_args("restart-service", r#"{"name":"WlanSvc"}"#).unwrap();
    assert_eq!(r, HelperRequest::RestartService { name: "WlanSvc".into() });
    assert_eq!(HelperRequest::from_args("system-files", "{}").unwrap(), HelperRequest::SystemFiles);
    let rejected = [
        ("restart-service", r#"{"name":"WinDefend"}"#),
        ("restart-service", r#"{"name":"WlanSvc","extra":1}"#),
        ("cmd", r#"{"line":"del /s c:\\"}"#),
        ("system-files", r#"{"action":"cleanup"}"#),
        ("sfc", "{}"),
        ("enable-device", r#"{"instance":"..\\..\\x"}"#),
        ("enable-device", r#"{"instance":"PCI\\VEN_1 & calc"}"#),
        ("cleanup", r#"{"drive":"C:\\Users"}"#),
        ("set-startup", r#"{"sub":"RunOnce","value":"x","enabled":false,"machine":false}"#),
        ("create-restore-point", r#"{"description":"line\nbreak"}"#),
        ("set-startup", r#"{"sub":"StartupFolder","value":"..\\x.lnk","enabled":false,"machine":false}"#),
        ("system-files", "not json"),
    ];
    for (action, params) in rejected {
        assert!(HelperRequest::from_args(action, params).is_err(), "{action} {params}");
    }
}

#[test]
fn startup_values() {
    assert_eq!(startup_approved(true, 99), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let off = startup_approved(false, 0x0102);
    assert_eq!(off[0], 3);
    assert_eq!(&off[4..6], &[2, 1]);
    assert!(!startup_is_on(Some(&off[..])));
    assert!(startup_is_on(Some(&[6u8, 0][..])));
    assert!(startup_is_on(None));
}

#[test]
fn driver_actions_take_only_well_formed_names() {
    let guid = "fac1fb01-e980-48a1-9e36-53f80abed5fc";
    let ok = [
        HelperRequest::DownloadDriver { update_id: guid.into(), instance: r"PCI\VEN_8086&DEV_9DF0\3&11583659&0&A3".into() },
        HelperRequest::InstallDriver {
            staging: "FixPoint-0123456789abcdef".into(),
            instance: r"SWC\VID_056A&PID_F004\1".into(),
            inf: "wacom_svc.inf".into(),
            version: "7.6.1.55".into(),
        },
        HelperRequest::RemoveDriver { inf: "oem42.inf".into() },
    ];
    for r in ok {
        assert_eq!(HelperRequest::from_args(r.action_id(), &r.params_json()), Ok(r));
    }
    let bad = [
        HelperRequest::DownloadDriver { update_id: "not-a-guid".into(), instance: r"PCI\X\1".into() },
        HelperRequest::InstallDriver {
            staging: r"..\..\Windows".into(),
            instance: r"PCI\X\1".into(),
            inf: "a.inf".into(),
            version: "1.0".into(),
        },
        HelperRequest::InstallDriver {
            staging: "FixPoint-0123456789abcdef".into(),
            instance: r"PCI\X\1".into(),
            inf: r"C:\evil\a.inf".into(),
            version: "1.0".into(),
        },
        HelperRequest::InstallDriver {
            staging: "FixPoint-0123456789abcdef".into(),
            instance: r"PCI\X\1".into(),
            inf: "a.inf".into(),
            version: "1.0 & del".into(),
        },
        HelperRequest::RemoveDriver { inf: "netkdnic.inf".into() },
        HelperRequest::RemoveDriver { inf: "oem1.inf.exe".into() },
        HelperRequest::InstallDriver {
            staging: "FixPoint-XYZ".into(),
            instance: r"PCI\X\1".into(),
            inf: "a.inf".into(),
            version: "1.0".into(),
        },
    ];
    for r in bad {
        assert!(r.validate().is_err(), "{r:?}");
    }
}

#[test]
fn cleanup_actions_take_only_well_formed_parameters() {
    let ok = [
        HelperRequest::UninstallApp { machine: true, wow64: false, key: "{23170F69-40C1-2702-2409-000001000000}".into() },
        HelperRequest::UninstallApp { machine: false, wow64: false, key: "Contoso Editor 2.1 (x64)".into() },
        HelperRequest::CleanJunk { drive: "C:".into(), kinds: vec![JunkKind::WindowsTemp, JunkKind::Thumbnails] },
        HelperRequest::RecycleLeftovers { paths: vec![r"C:\Program Files\Contoso".into()] },
    ];
    for r in ok {
        assert_eq!(HelperRequest::from_args(r.action_id(), &r.params_json()), Ok(r));
    }
    let bad = [
        HelperRequest::UninstallApp { machine: true, wow64: false, key: r"..\..\Run".into() },
        HelperRequest::UninstallApp { machine: true, wow64: false, key: String::new() },
        HelperRequest::UninstallApp { machine: true, wow64: false, key: "a\nb".into() },
        HelperRequest::CleanJunk { drive: "C:".into(), kinds: Vec::new() },
        HelperRequest::CleanJunk { drive: "C:".into(), kinds: vec![JunkKind::Thumbnails, JunkKind::Thumbnails] },
        HelperRequest::CleanJunk { drive: "C:".into(), kinds: vec![JunkKind::UserTemp] },
        HelperRequest::CleanJunk { drive: r"C:\Users".into(), kinds: vec![JunkKind::Thumbnails] },
        HelperRequest::RecycleLeftovers { paths: Vec::new() },
        HelperRequest::RecycleLeftovers { paths: vec![r"C:\Program Files\..\Windows".into()] },
        HelperRequest::RecycleLeftovers { paths: vec![r"C:\Program Files\*".into()] },
        HelperRequest::RecycleLeftovers { paths: vec![r"\\server\share\x".into()] },
        HelperRequest::RecycleLeftovers { paths: vec!["relative\\x".into()] },
        HelperRequest::RecycleLeftovers { paths: vec![r"C:\x".into(); MAX_LEFTOVERS + 1] },
    ];
    for r in bad {
        assert!(r.validate().is_err(), "{r:?}");
    }
    // A command line can't be smuggled in: unknown fields are refused.
    assert!(HelperRequest::from_args("uninstall-app", r#"{"machine":true,"wow64":false,"key":"x","command":"calc.exe"}"#).is_err());
}

#[test]
fn windows_security_startup_entries_are_never_switched_off() {
    for value in ["SecurityHealth", "securityhealth", "WindowsDefender"] {
        let off = HelperRequest::SetStartup { sub: "Run".into(), value: value.into(), enabled: false, machine: true };
        assert!(off.validate().is_err(), "{value}");
        let on = HelperRequest::SetStartup { sub: "Run".into(), value: value.into(), enabled: true, machine: true };
        assert!(on.validate().is_ok(), "{value}");
    }
}

#[test]
fn params_round_trip_without_the_action() {
    let r = HelperRequest::SetStartup { sub: "Run".into(), value: "Contoso".into(), enabled: false, machine: true };
    let params = r.params_json();
    assert!(!params.contains("action"));
    assert_eq!(HelperRequest::from_args(r.action_id(), &params).unwrap(), r);
    let device = HelperRequest::EnableDevice { instance: r"ROOT\KDNIC\0000".into() };
    assert_eq!(HelperRequest::from_args("enable-device", &device.params_json()).unwrap(), device);
}
