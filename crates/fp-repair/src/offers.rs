//! What the Repair Centre offers: repairs recommended by the last scan's findings, the
//! other repairs FixPoint can run, and guides for what it won't do itself.

use fp_model::{Finding, PlanKind, RepairGuide, RepairOffer};

use crate::host::RepairHost;
use crate::plans::{self, Subject};

fn offer(host: &dyn RepairHost, kind: PlanKind, target: Option<&str>, reason: String, finding: Option<&str>, admin_declined: bool) -> RepairOffer {
    let (plan, label, unavailable) = match host.resolve(kind, target) {
        Ok(t) => (plans::plan(kind, target, &t.subject), Some(t.subject.label), None),
        Err(why) => {
            let fallback = Subject { label: "this item".into(), elevated: true };
            (plans::plan(kind, target, &fallback), None, Some(why))
        }
    };
    RepairOffer {
        requires_admin: admin_declined && plan.needs_elevation,
        target: label.filter(|_| kind.has_target()),
        plan,
        reason,
        finding_id: finding.map(str::to_owned),
        unavailable,
    }
}

fn push(o: RepairOffer, out: &mut Vec<RepairOffer>) {
    if !out.iter().any(|x| x.plan.id == o.plan.id) {
        out.push(o);
    }
}

/// Offers for the findings first (in the findings' order), then everything else FixPoint
/// can run. Startup entries are listed one by one so the user picks which to switch off.
pub fn offers(host: &dyn RepairHost, findings: &[Finding], admin_declined: bool) -> Vec<RepairOffer> {
    let mut out: Vec<RepairOffer> = Vec::new();
    let startup = host.startup_targets();
    for f in findings {
        for id in &f.recommended {
            let Some((kind, target)) = PlanKind::parse(&id.0) else { continue };
            if kind == PlanKind::DisableStartup && target.is_none() {
                for (key, name) in startup.as_deref().unwrap_or_default() {
                    let reason = format!("{name} is one of the apps that start when you sign in.");
                    push(offer(host, kind, Some(key.as_str()), reason, Some(f.id.as_str()), admin_declined), &mut out);
                }
                continue;
            }
            push(offer(host, kind, target, f.title.clone(), Some(f.id.as_str()), admin_declined), &mut out);
        }
    }
    for (key, reason) in host.driver_targets() {
        push(offer(host, PlanKind::UpdateDriver, Some(key.as_str()), reason, None, admin_declined), &mut out);
    }
    let general = [
        (PlanKind::NetworkQuickFix, "For when websites won't load or the connection keeps dropping."),
        (PlanKind::Cleanup, "Frees space taken by temporary files and caches."),
        (PlanKind::SystemFiles, "For crashes or errors that may come from damaged Windows files."),
    ];
    for (kind, reason) in general {
        push(offer(host, kind, None, reason.into(), None, admin_declined), &mut out);
    }
    if let Ok(list) = &startup {
        for (key, name) in list {
            let reason = format!("{name} starts when you sign in.");
            push(offer(host, PlanKind::DisableStartup, Some(key.as_str()), reason, None, admin_declined), &mut out);
        }
    }
    out
}

/// The offer for one plan ID (used for History's "Undo"), or `None` if the ID is refused.
pub fn offer_for(host: &dyn RepairHost, plan_id: &str, reason: &str, admin_declined: bool) -> Option<RepairOffer> {
    let (kind, target) = crate::policy::admit(plan_id).ok()?;
    Some(offer(host, kind, target.as_deref(), reason.to_owned(), None, admin_declined))
}

fn guide(id: &str, title: &str, summary: &str, steps: &[&str], why_guided: &str) -> RepairGuide {
    RepairGuide {
        id: id.into(),
        title: title.into(),
        summary: summary.into(),
        steps: steps.iter().map(|s| (*s).to_owned()).collect(),
        why_guided: why_guided.into(),
    }
}

/// Step-by-step guides for high-risk or personal choices FixPoint won't make (H6).
pub fn guides() -> Vec<RepairGuide> {
    vec![
        guide(
            "network-reset",
            "Reset all network settings",
            "When the quick network refresh didn't help: Windows removes and reinstalls every network adapter.",
            &[
                "Open Settings, then Network & internet.",
                "Select Advanced network settings, then Network reset.",
                "Select Reset now and confirm. Windows restarts after 5 minutes.",
                "After the restart, reconnect to Wi-Fi and set up any VPN again.",
            ],
            "It deletes saved Wi-Fi passwords, VPNs and virtual adapters and restarts the PC. That's high risk, so FixPoint only guides it.",
        ),
        guide(
            "storage-sense",
            "Turn on Storage Sense",
            "Windows can clear temporary files and old Recycle Bin items on a schedule.",
            &[
                "Open Settings, then System, then Storage.",
                "Turn on Storage Sense.",
                "Select Storage Sense to choose how often it runs and what it may clear.",
            ],
            "It's a setting about your files (the Recycle Bin and Downloads can be included), so you choose it.",
        ),
        guide(
            "back-up",
            "Back up before a drive fails",
            "For a drive whose own health check warns of trouble. A copy elsewhere is the only protection.",
            &[
                "Copy the files you can't lose (Documents, Pictures, Desktop) to an external drive or a cloud folder now.",
                "For regular backups, open Control Panel, then File History, and turn it on with an external drive.",
                "Avoid disk repair and defragmenting tools on this drive: they add wear. Replace the drive, then restore your files.",
            ],
            "Which files matter and where they go is your choice; FixPoint never copies, moves or deletes your files.",
        ),
        guide(
            "cooling",
            "Help the PC cool down",
            "For a processor or other part that stays hot through a scan.",
            &[
                "Make sure the air vents aren't blocked. Use a laptop on a desk, not on a bed, sofa or lap.",
                "Close programs you aren't using (Apps shows what's busy right now).",
                "If the fan is loud or the vents are dusty, clean them as the PC maker's manual describes, or have it serviced.",
                "Check the PC maker's own app for a cooling or fan mode.",
            ],
            "Heat comes from the PC's surroundings and hardware, which FixPoint can't change.",
        ),
        guide(
            "restart",
            "Restart to finish updates",
            "Some updates and repairs only take effect after a restart.",
            &["Save your work.", "Open Start, select Power, then Update and restart (or Restart)."],
            "FixPoint never restarts your PC; you choose when.",
        ),
        guide(
            "system-restore",
            "Undo changes with System Restore",
            "Takes Windows back to a restore point, such as the one FixPoint makes before system-file repairs.",
            &[
                "Open Start and type \"Create a restore point\", then open it.",
                "Select System Restore, then Next.",
                "Pick the restore point (FixPoint's start with \"FixPoint:\"), then Next and Finish.",
                "Windows restarts and restores system files and settings. Your documents aren't changed.",
            ],
            "It changes many system files and restarts the PC, so only you should start it.",
        ),
        guide(
            "driver-update",
            "Get a driver from an official source",
            "For devices whose driver is missing, damaged or reports an error.",
            &[
                "Open Settings, then Windows Update, then Advanced options, then Optional updates.",
                "Under Driver updates, select the driver for the device and install it.",
                "If none is listed, get it from your PC or device maker's support website.",
            ],
            "FixPoint installs drivers only from Windows Update, after every trust check passes (Drivers → Driver updates). For anything else, the device maker's own site is the official source.",
        ),
    ]
}
