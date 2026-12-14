//! What each junk-file category is, in plain words, with the sizes measured on this PC.
//! Nothing outside these known locations is ever offered.

use fp_model::{Availability, DriveSpace, JunkCategory, JunkKind, JunkReport, RecycleBinInfo};

struct Text {
    title: &'static str,
    explanation: &'static str,
    needs_admin: bool,
    method: &'static str,
    preselected: bool,
    caution: Option<&'static str>,
}

const DISK_CLEANUP: &str = "Windows Disk Cleanup";

fn text(kind: JunkKind) -> Text {
    match kind {
        JunkKind::UserTemp => Text {
            title: "Your temporary files",
            explanation: "Files apps left in your temp folder. Only files nobody has changed for a day are removed, and any a program has open are skipped.",
            needs_admin: false,
            method: "FixPoint",
            preselected: true,
            caution: None,
        },
        JunkKind::WindowsTemp => Text {
            title: "Windows temporary files",
            explanation: "Temporary files Windows and installers left in the Windows Temp folder.",
            needs_admin: true,
            method: DISK_CLEANUP,
            preselected: true,
            caution: None,
        },
        JunkKind::UpdateCleanup => Text {
            title: "Windows Update cleanup",
            explanation: "Older copies of Windows components that newer updates replaced. Windows works out the size while it cleans.",
            needs_admin: true,
            method: DISK_CLEANUP,
            preselected: false,
            caution: Some("Afterwards you can't uninstall the updates it tidies up, and it can take several minutes."),
        },
        JunkKind::DeliveryOptimization => Text {
            title: "Delivery Optimization files",
            explanation: "Update files Windows kept to share with other PCs. Windows downloads them again if it needs them.",
            needs_admin: true,
            method: DISK_CLEANUP,
            preselected: true,
            caution: None,
        },
        JunkKind::Thumbnails => Text {
            title: "Thumbnail cache",
            explanation: "Small previews of your pictures and videos. Windows makes them again when you open a folder.",
            needs_admin: true,
            method: DISK_CLEANUP,
            preselected: false,
            caution: Some("File Explorer may be slower to show previews for a while."),
        },
        JunkKind::CrashDumps => Text {
            title: "Crash dumps and error reports",
            explanation: "Records Windows saved when an app or Windows itself crashed.",
            needs_admin: true,
            method: DISK_CLEANUP,
            preselected: true,
            caution: Some("If you're working with support on a crash, keep these until it's solved."),
        },
    }
}

/// The junk report from measured sizes (`(kind, size, partial)` per category).
pub fn junk_report(
    sizes: Vec<(JunkKind, Availability<f64>, bool)>,
    recycle_bin: Availability<RecycleBinInfo>,
    space: Availability<DriveSpace>,
) -> JunkReport {
    let mut categories: Vec<JunkCategory> = sizes
        .into_iter()
        .map(|(kind, size, partial)| {
            let t = text(kind);
            // Nothing there: offered, but not ticked.
            let empty = matches!(size, Availability::Value(b) if b < 1.0);
            JunkCategory {
                kind,
                title: t.title.into(),
                explanation: t.explanation.into(),
                size,
                partial,
                needs_admin: t.needs_admin,
                method: t.method.into(),
                preselected: t.preselected && !empty,
                caution: t.caution.map(Into::into),
            }
        })
        .collect();
    categories.sort_by_key(|c| c.kind);
    categories.dedup_by_key(|c| c.kind);
    JunkReport { categories, recycle_bin, space }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_is_explained_and_only_user_temp_runs_without_admin() {
        let sizes = JunkKind::ALL.iter().map(|k| (*k, Availability::Value(1e6), false)).collect();
        let r = junk_report(sizes, Availability::PermissionRequired, Availability::PermissionRequired);
        assert_eq!(r.categories.len(), JunkKind::ALL.len());
        for c in &r.categories {
            assert!(!c.title.is_empty() && !c.explanation.is_empty());
            assert_eq!(c.needs_admin, c.kind != JunkKind::UserTemp, "{:?}", c.kind);
        }
        let update = r.categories.iter().find(|c| c.kind == JunkKind::UpdateCleanup).unwrap();
        assert!(!update.preselected && update.caution.is_some());
    }

    #[test]
    fn empty_or_unknown_sizes_stay_honest() {
        let sizes = vec![
            (JunkKind::UserTemp, Availability::Value(0.0), false),
            (JunkKind::WindowsTemp, Availability::PermissionRequired, false),
            (JunkKind::UserTemp, Availability::Value(5.0), false),
        ];
        let r = junk_report(sizes, Availability::PermissionRequired, Availability::PermissionRequired);
        assert_eq!(r.categories.len(), 2, "one entry per category");
        assert!(!r.categories[0].preselected, "nothing to clear");
        assert_eq!(r.categories[1].size, Availability::PermissionRequired, "never shown as 0");
        assert!(r.categories[1].preselected);
    }
}
