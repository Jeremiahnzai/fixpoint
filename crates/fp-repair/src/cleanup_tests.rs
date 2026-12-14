use std::cell::{Cell, RefCell};
use std::fs;

use super::*;

struct Fake {
    free: Cell<f64>,
    freed_by_helper: f64,
    helper: Result<(), HostError>,
    requests: RefCell<Vec<(HelperRequest, bool)>>,
    delete_on_recycle: bool,
}

impl Fake {
    fn new(helper: Result<(), HostError>) -> Self {
        Self { free: Cell::new(1e9), freed_by_helper: 3e9, helper, requests: RefCell::default(), delete_on_recycle: true }
    }
}

impl CleanHost for Fake {
    fn space(&self) -> Availability<DriveSpace> {
        Availability::Value(DriveSpace { mount: "C:".into(), total_bytes: 250e9, free_bytes: self.free.get() })
    }
    fn clean_user_temp(&self) -> Result<TempClean, String> {
        self.free.set(self.free.get() + 5e8);
        Ok(TempClean { files_removed: 40, skipped: 3 })
    }
    fn recycle(&self, path: &Path) -> RecycleOutcome {
        if self.delete_on_recycle {
            let _ = fs::remove_dir_all(path);
        }
        RecycleOutcome::Recycled
    }
    fn run(&self, req: &HelperRequest, elevate: bool, _sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        self.requests.borrow_mut().push((req.clone(), elevate));
        self.helper.clone()?;
        if let HelperRequest::RecycleLeftovers { paths } = req {
            for p in paths {
                let _ = fs::remove_dir_all(p);
            }
        }
        self.free.set(self.free.get() + self.freed_by_helper);
        Ok(ActionReport { ok: true, detail: "Windows Disk Cleanup finished".into(), restart: false })
    }
}

#[test]
fn freed_space_is_measured_and_admin_kinds_share_one_prompt() {
    let host = Fake::new(Ok(()));
    let mut messages = Vec::new();
    let r = clean_junk(&[JunkKind::Thumbnails, JunkKind::UserTemp, JunkKind::WindowsTemp, JunkKind::UserTemp], &host, &mut |m| messages.push(m));
    assert_eq!(r.freed_bytes, Some(3.5e9));
    assert_eq!(r.skipped_in_use, 3);
    let requests = host.requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0], (HelperRequest::CleanJunk { drive: "C:".into(), kinds: vec![JunkKind::WindowsTemp, JunkKind::Thumbnails] }, true));
    assert!(matches!(messages.last(), Some(CleanMessage::Finished { .. })));
}

#[test]
fn declined_permission_skips_windows_cleanup_but_keeps_temp_results() {
    let host = Fake::new(Err(HostError::ElevationDenied));
    let mut states = Vec::new();
    let r = clean_junk(&[JunkKind::UserTemp, JunkKind::CrashDumps], &host, &mut |m| {
        if let CleanMessage::Category { category, state, .. } = m {
            states.push((category, state));
        }
    });
    assert_eq!(r.freed_bytes, Some(5e8));
    assert!(states.contains(&(JunkKind::CrashDumps, CleanState::Skipped)));
    assert!(states.contains(&(JunkKind::UserTemp, CleanState::Done)));
    assert_eq!(r.notes.len(), 1);
}

#[test]
fn unmeasured_space_is_never_reported_as_freed() {
    struct NoSpace(Fake);
    impl CleanHost for NoSpace {
        fn space(&self) -> Availability<DriveSpace> {
            Availability::PermissionRequired
        }
        fn clean_user_temp(&self) -> Result<TempClean, String> {
            self.0.clean_user_temp()
        }
        fn recycle(&self, path: &Path) -> RecycleOutcome {
            self.0.recycle(path)
        }
        fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
            self.0.run(req, elevate, sink)
        }
    }
    let r = clean_junk(&[JunkKind::UserTemp], &NoSpace(Fake::new(Ok(()))), &mut |_| {});
    assert_eq!(r.freed_bytes, None);
}

#[test]
fn recycled_means_gone() {
    let base = std::env::temp_dir().join(format!("fp-recycle-{}", std::process::id()));
    let (mine, admin, stuck) = (base.join("mine"), base.join("admin"), base.join("stuck"));
    for d in [&mine, &admin, &stuck] {
        fs::create_dir_all(d).unwrap();
    }
    let host = Fake::new(Ok(()));
    let r = recycle_leftovers(&[(mine.clone(), false), (admin.clone(), true)], &host);
    assert!(r.iter().all(|x| x.outcome == RecycleOutcome::Recycled), "{r:?}");
    assert!(matches!(host.requests.borrow()[0], (HelperRequest::RecycleLeftovers { .. }, true)));

    let host = Fake { delete_on_recycle: false, ..Fake::new(Ok(())) };
    let r = recycle_leftovers(&[(stuck.clone(), false)], &host);
    assert!(matches!(r[0].outcome, RecycleOutcome::Failed { .. }), "still there is not recycled");

    let host = Fake::new(Err(HostError::ElevationDenied));
    let r = recycle_leftovers(&[(stuck.clone(), true)], &host);
    assert_eq!(r[0].outcome, RecycleOutcome::Declined);
    let _ = fs::remove_dir_all(base);
}
