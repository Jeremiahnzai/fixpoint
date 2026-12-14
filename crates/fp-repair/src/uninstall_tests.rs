use std::cell::RefCell;
use std::collections::HashMap;

use super::*;

/// What the fake uninstaller does for one app.
#[derive(Clone, Copy)]
enum Script {
    /// Exits with this code and the app is gone after this many lookups.
    Removes { code: i64, after: u32 },
    /// Exits with this code and the app stays.
    Stays(i64),
    Declined,
}

struct Fake {
    restore_ok: bool,
    scripts: HashMap<String, Script>,
    lookups: RefCell<HashMap<String, u32>>,
    runs: RefCell<Vec<(String, bool)>>,
}

impl Fake {
    fn new(restore_ok: bool, scripts: &[(&str, Script)]) -> Self {
        Self {
            restore_ok,
            scripts: scripts.iter().map(|(k, s)| ((*k).to_owned(), *s)).collect(),
            lookups: RefCell::default(),
            runs: RefCell::default(),
        }
    }
}

fn key_of(id: &AppId) -> String {
    match id {
        AppId::Desktop { key, .. } => key.clone(),
        AppId::Store { full_name } => full_name.clone(),
    }
}

impl UninstallHost for Fake {
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        let name = match req {
            HelperRequest::CreateRestorePoint { .. } => {
                self.runs.borrow_mut().push(("restore".into(), elevate));
                let detail = if self.restore_ok { "Restore point created" } else { "System Protection is off" };
                return Ok(ActionReport { ok: self.restore_ok, detail: detail.into(), restart: false });
            }
            HelperRequest::UninstallApp { key, .. } => key.clone(),
            other => panic!("unexpected {other:?}"),
        };
        self.runs.borrow_mut().push((name.clone(), elevate));
        let code = match self.scripts[&name] {
            Script::Declined => return Err(HostError::ElevationDenied),
            Script::Removes { code, .. } | Script::Stays(code) => code,
        };
        sink.event(&HelperEvent::Exit { code });
        Ok(ActionReport { ok: code == 0, detail: String::new(), restart: false })
    }

    fn remove_store(&self, full_name: &str) -> Result<(), String> {
        self.runs.borrow_mut().push((full_name.to_owned(), false));
        Ok(())
    }

    fn installed(&self, id: &AppId) -> Availability<bool> {
        let key = key_of(id);
        let mut lookups = self.lookups.borrow_mut();
        let n = lookups.entry(key.clone()).or_insert(0);
        *n += 1;
        match self.scripts.get(&key) {
            Some(Script::Removes { after, .. }) => Availability::Value(*n < *after),
            Some(_) => Availability::Value(true),
            None => Availability::Value(false),
        }
    }

    fn leftovers(&self, app: &QueuedApp) -> Vec<LeftoverFolder> {
        vec![LeftoverFolder { path: format!(r"C:\Users\me\AppData\Roaming\{}", app.name), bytes: Some(10.0), needs_admin: false, location: "AppData".into() }]
    }

    fn wait(&self, _d: Duration) {}
}

#[derive(Default)]
struct Io {
    messages: Vec<UninstallMessage>,
    answer: bool,
    cancel_after_first: bool,
}

impl UninstallIo for Io {
    fn emit(&mut self, msg: UninstallMessage) {
        self.messages.push(msg);
    }
    fn decide(&mut self, _question: &str) -> bool {
        self.answer
    }
    fn cancel_requested(&self) -> bool {
        self.cancel_after_first && self.messages.iter().any(|m| matches!(m, UninstallMessage::Done { .. }))
    }
}

fn desktop(key: &str, machine: bool) -> QueuedApp {
    QueuedApp {
        id: AppId::Desktop { machine, wow64: false, key: key.into() },
        name: key.into(),
        publisher: None,
        install_location: None,
        protected: None,
        uninstall: UninstallSupport::Supported { admin: machine },
    }
}

fn outcomes(r: &QueueResult) -> Vec<UninstallOutcome> {
    r.iter().map(|(_, o, _)| o.clone()).collect()
}

#[test]
fn restore_point_first_then_one_at_a_time_and_verified() {
    let host = Fake::new(true, &[("Game", Script::Removes { code: 0, after: 3 }), ("Tool", Script::Stays(0))]);
    let mut io = Io::default();
    let r = run_queue(&[desktop("Game", true), desktop("Tool", false)], &host, &mut io);
    assert_eq!(outcomes(&r), vec![UninstallOutcome::Removed { restart: false }, UninstallOutcome::StillInstalled]);
    assert_eq!(*host.runs.borrow(), vec![("restore".into(), true), ("Game".into(), true), ("Tool".into(), false)]);
    assert_eq!(r[0].2.len(), 1, "leftovers listed for a removed app");
    assert!(r[1].2.is_empty(), "none for one still installed");
    assert!(matches!(io.messages[0], UninstallMessage::Restore { state: RestoreState::Creating, .. }));
    assert!(matches!(io.messages.last(), Some(UninstallMessage::Finished { cancelled: false })));
}

#[test]
fn no_restore_point_for_per_user_apps_only() {
    let host = Fake::new(true, &[("Tool", Script::Removes { code: 0, after: 1 })]);
    let mut io = Io::default();
    run_queue(&[desktop("Tool", false)], &host, &mut io);
    assert!(matches!(io.messages[0], UninstallMessage::Restore { state: RestoreState::NotNeeded, .. }));
    assert!(host.runs.borrow().iter().all(|(n, _)| n != "restore"));
}

#[test]
fn failed_restore_point_asks_and_a_no_changes_nothing() {
    let host = Fake::new(false, &[("Game", Script::Removes { code: 0, after: 1 })]);
    let mut io = Io { answer: false, ..Io::default() };
    let r = run_queue(&[desktop("Game", true)], &host, &mut io);
    assert!(matches!(r[0].1, UninstallOutcome::NotRun { .. }));
    assert_eq!(host.runs.borrow().len(), 1, "only the restore point was attempted");
    assert!(io.messages.iter().any(|m| matches!(m, UninstallMessage::Decision { .. })));

    let host = Fake::new(false, &[("Game", Script::Removes { code: 0, after: 1 })]);
    let mut io = Io { answer: true, ..Io::default() };
    let r = run_queue(&[desktop("Game", true)], &host, &mut io);
    assert_eq!(r[0].1, UninstallOutcome::Removed { restart: false });
}

#[test]
fn outcomes_follow_the_fresh_lookup_and_exit_codes() {
    let host = Fake::new(
        true,
        &[
            ("Cancelled", Script::Stays(1602)),
            ("Broken", Script::Stays(1603)),
            ("Reboot", Script::Stays(3010)),
            ("Gone", Script::Removes { code: 3010, after: 1 }),
            ("Nope", Script::Declined),
        ],
    );
    let apps: Vec<QueuedApp> = ["Cancelled", "Broken", "Reboot", "Gone", "Nope"].iter().map(|k| desktop(k, true)).collect();
    let r = run_queue(&apps, &host, &mut Io::default());
    let o = outcomes(&r);
    assert_eq!(o[0], UninstallOutcome::Cancelled);
    assert!(matches!(&o[1], UninstallOutcome::Failed { code: Some(1603), reason } if !reason.is_empty()));
    assert_eq!(o[2], UninstallOutcome::RestartNeeded);
    assert_eq!(o[3], UninstallOutcome::Removed { restart: true });
    assert!(matches!(o[4], UninstallOutcome::NotRun { .. }));
}

#[test]
fn protected_and_unsupported_apps_never_run_and_cancel_stops_the_rest() {
    let mut runtime = desktop("Runtime", true);
    runtime.protected = Some("Other apps need this to run.".into());
    let mut odd = desktop("Odd", false);
    odd.uninstall = UninstallSupport::Unsupported { reason: "Its uninstaller is outside the allowed folders".into() };
    let host = Fake::new(true, &[("A", Script::Removes { code: 0, after: 1 }), ("B", Script::Removes { code: 0, after: 1 })]);
    let mut io = Io { cancel_after_first: true, ..Io::default() };
    let r = run_queue(&[runtime, odd, desktop("A", false), desktop("B", false)], &host, &mut io);
    let o = outcomes(&r);
    assert!(matches!(&o[0], UninstallOutcome::NotRun { reason } if reason.starts_with("Protected")));
    assert!(matches!(o[1], UninstallOutcome::NotRun { .. }));
    // The first two "Done" messages make the fake ask to cancel before "A" starts.
    assert!(matches!(&o[2], UninstallOutcome::NotRun { reason } if reason.starts_with("Cancelled")));
    assert!(host.runs.borrow().is_empty(), "nothing ran: {:?}", host.runs.borrow());
    assert!(matches!(io.messages.last(), Some(UninstallMessage::Finished { cancelled: true })));
}

#[test]
fn store_apps_are_removed_without_admin() {
    let host = Fake::new(true, &[]);
    let store = QueuedApp {
        id: AppId::Store { full_name: "Contoso.App_1.0.0.0_x64__abc".into() },
        name: "App".into(),
        publisher: None,
        install_location: None,
        protected: None,
        uninstall: UninstallSupport::Supported { admin: false },
    };
    let r = run_queue(&[store], &host, &mut Io::default());
    assert_eq!(r[0].1, UninstallOutcome::Removed { restart: false });
    assert_eq!(*host.runs.borrow(), vec![("Contoso.App_1.0.0.0_x64__abc".to_owned(), false)]);
}
