//! M6 on a real Windows: repairs run end to end through `fp-helper`, then are verified.
//! They change the machine (a service, a device, a startup entry), so they only ever run in
//! a throwaway VM (§11): they need `--features vm-tests` *and* `FIXPOINT_VM=1`, which only
//! the CI runner sets. `FP_HELPER` points at a built `fp-helper.exe`.
//!
//! Not run here: the network refresh (renewing addresses can cut the runner off), Disk
//! Cleanup and SFC/DISM (tens of minutes); the fake-host tests cover their logic.
#![cfg(all(windows, feature = "vm-tests"))]

use std::path::PathBuf;
use std::process::Command;

use fp_model::helper::{HelperRequest, RESTARTABLE_SERVICES};
use fp_model::{Outcome, RepairEnd, RepairMessage, RepairPlanId, RepairResult};
use fp_platform::{RunState, ServiceRole, StartType};
use fp_repair::{run, ActionSink, Consent, HelperRunner, Launcher, RepairHost, Request, RunIo, SystemHost};

fn in_vm() {
    assert_eq!(std::env::var("FIXPOINT_VM").as_deref(), Ok("1"), "refusing to change this machine outside a VM");
}

fn helper() -> PathBuf {
    std::env::var_os("FP_HELPER").map(PathBuf::from).expect("FP_HELPER points at fp-helper.exe")
}

fn host() -> SystemHost {
    SystemHost::with_support(fp_platform::native(), Box::new(Launcher::new(helper())), true)
}

#[derive(Default)]
struct Io(Vec<RepairMessage>);

impl RunIo for Io {
    fn emit(&mut self, msg: RepairMessage) {
        if let RepairMessage::Log { line } = &msg {
            eprintln!("  {}", line.text);
        }
        self.0.push(msg);
    }
    fn decide(&mut self, question: &str) -> bool {
        eprintln!("  decision: {question} → no");
        false
    }
    fn cancel_requested(&self) -> bool {
        false
    }
}

fn repair(host: &SystemHost, id: &str) -> RepairResult {
    let req = Request { plan_id: id.into(), consent: Some(Consent { plan: RepairPlanId(id.into()) }) };
    let r = run(&req, host, &mut Io::default());
    eprintln!("{id}: {:?} — {}\n  before {:?}\n  after {:?}", r.end, r.summary, r.before, r.after);
    r
}

fn outcome(r: &RepairResult) -> Option<Outcome> {
    match r.end {
        RepairEnd::Completed { outcome } => Some(outcome),
        _ => None,
    }
}

fn cmd(exe: &str, args: &[&str]) -> i32 {
    // Argument arrays, never a shell (H3).
    let out = Command::new(exe).args(args).output().expect("tool runs");
    eprintln!("{exe} {args:?} → {:?}", out.status.code());
    out.status.code().unwrap_or(-1)
}

fn service_state(name: &str) -> Option<(RunState, StartType)> {
    let role = ServiceRole::from_windows_service(name)?;
    let reading = fp_platform::native().device_probe().service(role);
    reading.status.value().copied().flatten().map(|s| (s.state, s.start))
}

#[test]
fn a_stopped_service_is_started_and_verified() {
    in_vm();
    let host = host();
    for name in RESTARTABLE_SERVICES {
        let Some((_, start)) = service_state(name) else { continue };
        if start == StartType::Disabled {
            continue;
        }
        cmd("sc.exe", &["stop", name]);
        for _ in 0..40 {
            if service_state(name).map(|s| s.0) == Some(RunState::Stopped) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        if service_state(name).map(|s| s.0) != Some(RunState::Stopped) {
            eprintln!("{name} couldn't be stopped for the test; trying the next");
            continue;
        }
        let r = repair(&host, &format!("restart-service:{name}"));
        assert_eq!(outcome(&r), Some(Outcome::VerifiedFixed), "{r:?}");
        assert_eq!((r.before[0].observed.as_str(), r.after[0].observed.as_str()), ("Stopped", "Running"));
        return;
    }
    panic!("no allowlisted service could be stopped on this image");
}

const DEVICES: [&str; 4] = [r"ROOT\KDNIC\", r"ROOT\RDPBUS\", r"ROOT\MSSMBIOS\", r"ROOT\UMBUS\"];

/// Turns the device back on when dropped, so a failed assertion can't leave it off.
struct Reenable(String);

impl Drop for Reenable {
    fn drop(&mut self) {
        cmd("pnputil.exe", &["/enable-device", &self.0]);
    }
}

#[test]
fn a_disabled_device_is_turned_back_on_and_verified() {
    in_vm();
    let host = host();
    let devices = fp_platform::native().device_probe().devices().expect("device list");
    for prefix in DEVICES {
        let Some(raw) = devices.iter().find(|d| d.instance_id.to_ascii_uppercase().starts_with(prefix)) else { continue };
        let id = raw.instance_id.clone();
        if cmd("pnputil.exe", &["/disable-device", &id]) != 0 {
            let _ = Reenable(id);
            continue;
        }
        let _guard = Reenable(id.clone());
        let r = repair(&host, &format!("enable-device:{}", fp_engine::devices::key(&id)));
        assert_eq!(outcome(&r), Some(Outcome::VerifiedFixed), "{r:?}");
        assert!(r.before[0].observed.contains("22"), "{:?}", r.before);
        return;
    }
    panic!("no candidate device could be disabled");
}

const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const ENTRY: &str = "FixPointVmTest";

struct RemoveEntry;

impl Drop for RemoveEntry {
    fn drop(&mut self) {
        cmd("reg.exe", &["delete", RUN, "/v", ENTRY, "/f"]);
        cmd("reg.exe", &["delete", APPROVED, "/v", ENTRY, "/f"]);
    }
}

#[test]
fn a_startup_entry_is_switched_off_then_back_on_and_both_are_verified() {
    in_vm();
    let notepad = r"C:\Windows\System32\notepad.exe";
    assert_eq!(cmd("reg.exe", &["add", RUN, "/v", ENTRY, "/t", "REG_SZ", "/d", notepad, "/f"]), 0);
    let _cleanup = RemoveEntry;
    let host = host();
    let targets = host.startup_targets().expect("startup list");
    let (key, _) = targets.iter().find(|(_, name)| name == ENTRY).expect("the test entry is listed").clone();

    let off = repair(&host, &format!("disable-startup:{key}"));
    assert_eq!(outcome(&off), Some(Outcome::VerifiedFixed), "{off:?}");
    assert_eq!((off.before[0].observed.as_str(), off.after[0].observed.as_str()), ("On", "Off"));
    let undo = off.undo.expect("switching off can be undone");

    let on = repair(&host, &undo.0);
    assert_eq!(outcome(&on), Some(Outcome::VerifiedFixed), "{on:?}");
    assert_eq!(on.after[0].observed, "On");
}

struct Quiet;

impl ActionSink for Quiet {
    fn step(&mut self, _: &str) {}
    fn progress(&mut self, _: Option<f32>, _: &str) {}
    fn line(&mut self, text: &str) {
        eprintln!("  {text}");
    }
    fn health(&mut self, _: &str, _: Option<bool>, _: &str) {}
}

#[test]
fn the_helper_answers_a_restore_point_request_either_way() {
    in_vm();
    // Server images have no System Restore; either way the helper must finish with a reason.
    let req = HelperRequest::CreateRestorePoint { description: "FixPoint VM test".into() };
    let launcher = Launcher::new(helper());
    let report = launcher.run(&req, true, &mut Quiet).expect("the helper ran and reported");
    eprintln!("restore point: ok={} {}", report.ok, report.detail);
    assert!(!report.detail.is_empty());
}

#[test]
fn the_helper_rejects_a_service_off_the_allowlist() {
    in_vm();
    let launcher = Launcher::new(helper());
    // Built by hand to get past the app-side checks: the helper must refuse it itself.
    let req = HelperRequest::RestartService { name: "WinDefend".into() };
    let err = launcher.run(&req, true, &mut Quiet).expect_err("rejected");
    eprintln!("{err:?}");
}
