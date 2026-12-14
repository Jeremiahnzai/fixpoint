//! Cleanup & Unused Apps: installed apps with an honest "last used", the uninstall queue,
//! junk files, large personal files and leftover folders. Reading runs on blocking threads;
//! anything that changes the PC runs only for items the user ticked and confirmed (H6), and
//! only for items this backend listed itself: an app ID or a path the UI sends is looked up
//! in what was offered, never used as given. Privileged work goes through `fp-helper` (H2).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use fp_engine::cleanup::{build_inventory, protection, CleanupConfig, ScreenTimeSeen};
use fp_model::{AppInventory, Availability, LeftoverFolder, RecycleOutcome, RecycleResult, UninstallMessage};
use fp_platform::{Platform, RawApp};
use fp_repair::{CleanupSystem, Launcher, QueuedApp, UninstallIo};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::AppState;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A path FixPoint listed (a large file or a leftover folder).
#[derive(Clone)]
pub(crate) struct Offered {
    pub path: PathBuf,
    pub needs_admin: bool,
}

struct ActiveQueue {
    cancel: Arc<AtomicBool>,
    answers: Sender<bool>,
}

pub struct Cleanup {
    pub(crate) host: Arc<CleanupSystem>,
    config: CleanupConfig,
    /// The last app list, by ID: what an uninstall request may name.
    apps: Mutex<HashMap<String, QueuedApp>>,
    /// Paths listed to the user, by lowercase path: what may be recycled or shown.
    pub(crate) offered: Mutex<HashMap<String, Offered>>,
    queue: Mutex<Option<ActiveQueue>>,
    pub(crate) large_scan: Mutex<Option<Arc<AtomicBool>>>,
    pub(crate) cleaning: AtomicBool,
}

impl Cleanup {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self {
            host: Arc::new(CleanupSystem::new(platform, Box::new(Launcher::beside_app()))),
            config: CleanupConfig::embedded(),
            apps: Mutex::default(),
            offered: Mutex::default(),
            queue: Mutex::default(),
            large_scan: Mutex::default(),
            cleaning: AtomicBool::new(false),
        }
    }

    pub(crate) fn offer(&self, path: &str, needs_admin: bool) {
        lock(&self.offered).insert(path.to_lowercase(), Offered { path: PathBuf::from(path), needs_admin });
    }

    pub(crate) fn offered(&self, path: &str) -> Option<Offered> {
        lock(&self.offered).get(&path.to_lowercase()).cloned()
    }

    fn queued(&self, raw: &RawApp) -> QueuedApp {
        QueuedApp {
            id: raw.id.clone(),
            name: raw.name.clone(),
            publisher: raw.publisher.clone(),
            install_location: raw.install_location.clone(),
            protected: protection(&self.config, &raw.name, raw.publisher.as_deref(), raw.family.as_deref()).map(|p| p.reason),
            uninstall: raw.uninstall.clone(),
        }
    }
}

pub(crate) fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Installed apps with protection and "last used". `measure`: also add up the folders of apps
/// whose installer didn't record a size (slower). Remembered for the uninstall queue.
#[tauri::command]
pub async fn cleanup_apps(app: AppHandle, measure: bool) -> Availability<AppInventory> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let raw = match state.platform.cleanup_probe().inventory(measure) {
            Availability::Value(raw) => raw,
            Availability::NotSupported { reason } => return Availability::NotSupported { reason },
            Availability::PermissionRequired => return Availability::PermissionRequired,
            Availability::Error(e) => return Availability::Error(e),
        };
        let queued: HashMap<String, QueuedApp> = raw.apps.iter().map(|a| (a.id.encode(), state.cleanup.queued(a))).collect();
        *lock(&state.cleanup.apps) = queued;
        let (enabled, last_day) = state.usage.last_seen();
        Availability::Value(build_inventory(raw, &ScreenTimeSeen { enabled, last_day }, &state.cleanup.config, now_ms()))
    })
    .await
    .unwrap_or_else(|e| Availability::Error(format!("Listing apps failed: {e}")))
}

struct QueueIo {
    app: AppHandle,
    channel: Channel<UninstallMessage>,
    cancel: Arc<AtomicBool>,
    answers: Receiver<bool>,
}

impl UninstallIo for QueueIo {
    fn emit(&mut self, msg: UninstallMessage) {
        // Leftovers become recyclable only once FixPoint has listed them.
        if let UninstallMessage::Done { leftovers, .. } = &msg {
            let state = self.app.state::<AppState>();
            for LeftoverFolder { path, needs_admin, .. } in leftovers {
                state.cleanup.offer(path, *needs_admin);
            }
        }
        let _ = self.channel.send(msg);
    }

    fn decide(&mut self, _question: &str) -> bool {
        self.answers.recv().unwrap_or(false)
    }

    fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Uninstall the apps the user confirmed in the review sheet, one at a time. IDs must come
/// from the last `cleanup_apps` list. Returns `false` if a queue is already running or
/// none of the IDs is known.
#[tauri::command]
pub fn start_uninstall(app: AppHandle, ids: Vec<String>, on_message: Channel<UninstallMessage>) -> bool {
    let state = app.state::<AppState>();
    let apps: Vec<QueuedApp> = {
        let known = lock(&state.cleanup.apps);
        let mut seen = std::collections::HashSet::new();
        ids.iter().filter(|id| seen.insert(id.as_str())).filter_map(|id| known.get(id).cloned()).collect()
    };
    let mut queue = lock(&state.cleanup.queue);
    if apps.is_empty() || queue.is_some() {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    *queue = Some(ActiveQueue { cancel: Arc::clone(&cancel), answers: tx });
    drop(queue);
    let host = Arc::clone(&state.cleanup.host);
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut io = QueueIo { app: handle.clone(), channel: on_message, cancel, answers: rx };
        let _ = fp_repair::run_queue(&apps, &*host, &mut io);
        *lock(&handle.state::<AppState>().cleanup.queue) = None;
    });
    true
}

/// The user's answer to a `decision` message (continue without a restore point?).
#[tauri::command]
pub fn answer_uninstall(state: State<'_, AppState>, yes: bool) -> bool {
    lock(&state.cleanup.queue).as_ref().is_some_and(|q| q.answers.send(yes).is_ok())
}

/// Stop before the next app. An uninstaller already open is never interrupted.
#[tauri::command]
pub fn cancel_uninstall(state: State<'_, AppState>) -> bool {
    let queue = lock(&state.cleanup.queue);
    let Some(q) = queue.as_ref() else { return false };
    q.cancel.store(true, Ordering::Relaxed);
    let _ = q.answers.send(false);
    true
}

/// Moves files or folders FixPoint listed to the Recycle Bin, after the user confirmed.
/// Anything else is refused. Each result comes from checking afterwards.
#[tauri::command]
pub async fn recycle_paths(app: AppHandle, paths: Vec<String>) -> Vec<RecycleResult> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let cleanup = &state.cleanup;
        let mut refused = Vec::new();
        let mut allowed: Vec<(PathBuf, bool)> = Vec::new();
        for p in paths.iter().take(fp_model::helper::MAX_LEFTOVERS * 8) {
            match cleanup.offered(p) {
                Some(o) if !allowed.iter().any(|(a, _)| a == &o.path) => allowed.push((o.path, o.needs_admin)),
                Some(_) => {}
                None => refused.push(RecycleResult {
                    path: p.clone(),
                    outcome: RecycleOutcome::Failed { reason: "FixPoint didn't list this, so it leaves it alone.".into() },
                }),
            }
        }
        let admin: Vec<(PathBuf, bool)> = allowed.iter().filter(|(_, a)| *a).cloned().collect();
        let mut results = fp_repair::recycle_leftovers(&allowed.into_iter().filter(|(_, a)| !*a).collect::<Vec<_>>(), &*cleanup.host);
        for chunk in admin.chunks(fp_model::helper::MAX_LEFTOVERS) {
            results.extend(fp_repair::recycle_leftovers(chunk, &*cleanup.host));
        }
        for r in &results {
            if matches!(r.outcome, RecycleOutcome::Recycled | RecycleOutcome::Missing) {
                lock(&cleanup.offered).remove(&r.path.to_lowercase());
            }
        }
        results.extend(refused);
        results
    })
    .await
    .unwrap_or_default()
}

/// Opens the folder holding a file FixPoint listed, with the file selected.
#[tauri::command]
pub async fn open_in_folder(app: AppHandle, path: String) -> bool {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let Some(o) = state.cleanup.offered(&path) else { return false };
        state.platform.cleanup_probe().open_folder(&o.path).is_ok()
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use fp_platform::AppId;

    use super::*;

    #[test]
    fn only_offered_paths_are_known_whatever_their_case() {
        let c = Cleanup::new(Arc::new(fp_platform::mock::MockPlatform::new(vec![10.0])));
        c.offer(r"C:\Users\me\Downloads\Big.iso", false);
        assert!(c.offered(r"c:\users\me\downloads\big.iso").is_some());
        assert!(c.offered(r"C:\Windows\System32").is_none());
        let raw = RawApp {
            id: AppId::Desktop { machine: true, wow64: false, key: "vc".into() },
            name: "Microsoft Visual C++ 2015-2022 Redistributable (x64)".into(),
            publisher: Some("Microsoft Corporation".into()),
            version: None,
            install_date: None,
            size: None,
            icon: None,
            uninstall: fp_model::UninstallSupport::Supported { admin: true },
            install_location: None,
            dirs: Vec::new(),
            exes: Vec::new(),
            family: None,
        };
        assert!(c.queued(&raw).protected.is_some(), "protected apps are refused by the queue too");
    }
}
