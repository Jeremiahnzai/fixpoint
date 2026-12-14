//! The protected-app rules in `cleanup.toml`. Add a case here when you add a rule.

use fp_model::ProtectKind;

use super::protect::has_word;
use super::{protection, CleanupConfig, EMBEDDED};

fn kind(name: &str, publisher: Option<&str>) -> Option<ProtectKind> {
    protection(&CleanupConfig::embedded(), name, publisher, None).map(|p| p.kind)
}

fn store_kind(name: &str, family: &str) -> Option<ProtectKind> {
    protection(&CleanupConfig::embedded(), name, None, Some(family)).map(|p| p.kind)
}

#[test]
fn embedded_rules_are_valid() {
    let c = CleanupConfig::embedded();
    assert_eq!(c.unused.default_days, 90);
    assert!(c.unused.choices.contains(&30) && c.unused.choices.contains(&180));
    assert!(c.protect.len() >= 5);
}

#[test]
fn rejects_typos_and_unusable_rules() {
    assert!(CleanupConfig::parse(&EMBEDDED.replace("default_days = 90", "default_days = 45")).is_err());
    assert!(CleanupConfig::parse(&EMBEDDED.replace("finding_days", "finding_dayz")).is_err());
    assert!(CleanupConfig::parse(&EMBEDDED.replace("w_history = 0.7", "w_history = 7")).is_err());
    assert!(CleanupConfig::parse(&EMBEDDED.replace("\"fixpoint\"", "\"FixPoint\"")).is_err(), "rules are lowercase");
    let no_match = "[unused]\nchoices = [90]\ndefault_days = 90\nfinding_days = 90\nfinding_min_gb = 5.0\nw_history = 0.7\nuser_impact = 0.3\n\n[[protect]]\nkind = \"runtime\"\nreason = \"x\"\n";
    assert!(CleanupConfig::parse(no_match).is_err());
}

#[test]
fn runtimes_are_protected() {
    for name in [
        "Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38.33135",
        "Microsoft .NET Runtime - 8.0.1 (x64)",
        "Microsoft Windows Desktop Runtime - 6.0.25 (x64)",
        "Microsoft ASP.NET Core 8.0.1 - Shared Framework (x64)",
        "Microsoft Edge WebView2 Runtime",
        "Java 8 Update 381 (64-bit)",
        "Eclipse Temurin JRE with Hotspot 17.0.9+9 (x64)",
        "NVIDIA PhysX System Software 9.23.1019",
    ] {
        assert_eq!(kind(name, Some("Microsoft Corporation")), Some(ProtectKind::Runtime), "{name}");
    }
}

#[test]
fn hardware_helpers_are_protected_with_the_fn_key_reason() {
    for (name, publisher) in [
        ("HP Hotkey Support", "HP Inc."),
        ("HP Audio Switch", "HP Inc."),
        ("HP System Event Utility", "HP Inc."),
        ("Realtek High Definition Audio Driver", "Realtek Semiconductor Corp."),
        ("Intel(R) Graphics Command Center", "Intel Corporation"),
        ("Synaptics Pointing Device Driver", "Synaptics Incorporated"),
        ("ELAN Touchpad 15.10", "ELAN Microelectronic Corp."),
        ("NVIDIA Graphics Driver 546.33", "NVIDIA Corporation"),
        ("Intel(R) Wireless Bluetooth(R)", "Intel Corporation"),
        ("Intel® Management Engine Components", "Intel Corporation"),
        ("Dolby Audio X2 Windows API SDK", "Dolby Laboratories, Inc."),
    ] {
        assert_eq!(kind(name, Some(publisher)), Some(ProtectKind::Hardware), "{name}");
    }
    let reason = protection(&CleanupConfig::embedded(), "HP Hotkey Support", None, None).unwrap().reason;
    assert_eq!(reason, "Your Fn keys, audio or other hardware may need this.");
}

#[test]
fn hardware_makers_are_protected_by_publisher() {
    assert_eq!(kind("Audio Console", Some("Realtek Semiconductor Corp.")), Some(ProtectKind::Hardware));
    assert_eq!(kind("SmartPad Settings", Some("Synaptics Incorporated")), Some(ProtectKind::Hardware));
}

#[test]
fn security_software_and_fixpoint_are_protected() {
    for name in ["Microsoft Defender", "Norton 360", "HP Wolf Security", "ESET Security", "Malwarebytes version 4.6", "Bitdefender Total Security"] {
        assert_eq!(kind(name, None), Some(ProtectKind::Security), "{name}");
    }
    assert_eq!(kind("FixPoint", Some("FixPoint")), Some(ProtectKind::FixPoint));
}

#[test]
fn store_packages_match_by_family() {
    assert_eq!(store_kind("Microsoft Store", "Microsoft.WindowsStore_8wekyb3d8bbwe"), Some(ProtectKind::System));
    assert_eq!(store_kind("App Installer", "Microsoft.DesktopAppInstaller_8wekyb3d8bbwe"), Some(ProtectKind::System));
    assert_eq!(store_kind("Realtek Audio Console", "RealtekSemiconductorCorp.RealtekAudioControl_dt26b99r8h8gj"), Some(ProtectKind::Hardware));
    assert_eq!(store_kind("Windows Security", "Microsoft.SecHealthUI_8wekyb3d8bbwe"), Some(ProtectKind::Security));
    assert_eq!(store_kind("Spotify Music", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0"), None);
}

#[test]
fn ordinary_apps_are_not_protected() {
    for (name, publisher) in [
        ("Google Chrome", "Google LLC"),
        ("Zoom Workplace (64-bit)", "Zoom Video Communications, Inc."),
        ("Spotify", "Spotify AB"),
        ("Password Reset Helper", "Contoso"),
        ("VLC media player", "VideoLAN"),
        ("Steam", "Valve Corporation"),
        ("Microsoft 365 - en-us", "Microsoft Corporation"),
        ("Python 3.12.1 (64-bit)", "Python Software Foundation"),
        ("Netflix", "Netflix, Inc."),
    ] {
        assert_eq!(kind(name, Some(publisher)), None, "{name}");
    }
}

#[test]
fn words_match_at_their_start_only() {
    assert!(has_word("eset security", "eset"));
    assert!(!has_word("password reset", "eset"));
    assert!(has_word("intel drivers", "driver"));
    assert!(has_word("microsoft .net runtime", ".net runtime"));
    assert!(!has_word("screwdriver", "driver"));
}
