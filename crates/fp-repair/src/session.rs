//! This session's repair History (memory only, H1), whether the user declined administrator
//! permission, and the optional repair log files (Settings → Logs): off by default,
//! bounded by age and size, and deletable.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use fp_model::{LogConfig, LogStatus, RepairEnd, RepairResult};

/// History keeps the most recent runs only.
const HISTORY_MAX: usize = 50;
/// Log files never add up to more than this; the oldest go first.
const LOGS_MAX_BYTES: u64 = 2 * 1024 * 1024;
const PREFIX: &str = "repairs-";

#[derive(Default)]
struct Inner {
    history: Vec<RepairResult>,
    admin_declined: bool,
    config: LogConfig,
    dir: Option<PathBuf>,
}

#[derive(Default)]
pub struct Session {
    inner: Mutex<Inner>,
}

fn log_files(dir: &Path) -> Vec<(PathBuf, SystemTime, u64)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(PathBuf, SystemTime, u64)> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(PREFIX))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (e.path(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
        })
        .collect();
    out.sort_by_key(|(_, t, _)| *t);
    out
}

/// Deletes files past the retention period, then the oldest until under the size cap.
fn prune(dir: &Path, retention_days: u16) {
    let keep = Duration::from_secs(u64::from(retention_days.clamp(1, 90)) * 86_400);
    let now = SystemTime::now();
    let mut files = log_files(dir);
    files.retain(|(path, t, _)| {
        let old = now.duration_since(*t).is_ok_and(|age| age > keep);
        !(old && fs::remove_file(path).is_ok())
    });
    let mut total: u64 = files.iter().map(|f| f.2).sum();
    for (path, _, len) in &files {
        if total <= LOGS_MAX_BYTES {
            break;
        }
        if fs::remove_file(path).is_ok() {
            total -= len;
        }
    }
}

fn file_name(started_unix_ms: f64) -> String {
    // One file per UTC day keeps names sortable without a calendar library.
    let day = (started_unix_ms / 86_400_000.0).floor() as i64;
    format!("{PREFIX}{day}.jsonl")
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Where log files go if the user turns logging on.
    pub fn set_dir(&self, dir: PathBuf) {
        self.lock().dir = Some(dir);
    }

    pub fn admin_declined(&self) -> bool {
        self.lock().admin_declined
    }

    pub fn history(&self) -> Vec<RepairResult> {
        self.lock().history.clone()
    }

    /// Adds a finished run to History and, if logging is on, to today's log file.
    pub fn record(&self, result: &RepairResult) {
        let mut st = self.lock();
        match result.end {
            RepairEnd::NeedsAdmin { .. } => st.admin_declined = true,
            // A run that got past the prompt shows the user said yes this time.
            RepairEnd::Completed { .. } => st.admin_declined = false,
            _ => {}
        }
        st.history.insert(0, result.clone());
        st.history.truncate(HISTORY_MAX);
        if let (true, Some(dir)) = (st.config.enabled, st.dir.clone()) {
            let retention = st.config.retention_days;
            drop(st);
            let _ = append(&dir, result, retention);
        }
    }

    pub fn configure(&self, mut config: LogConfig) -> LogStatus {
        config.retention_days = config.retention_days.clamp(1, 90);
        let dir = {
            let mut st = self.lock();
            st.config = config;
            st.dir.clone()
        };
        if let Some(dir) = dir {
            prune(&dir, config.retention_days);
        }
        self.status()
    }

    pub fn status(&self) -> LogStatus {
        let (config, dir) = {
            let st = self.lock();
            (st.config, st.dir.clone())
        };
        let files = dir.as_deref().map(log_files).unwrap_or_default();
        LogStatus {
            config,
            files: u32::try_from(files.len()).unwrap_or(u32::MAX),
            bytes: files.iter().map(|f| f.2 as f64).sum(),
        }
    }

    /// Deletes every repair log file. History in memory is kept until the app closes.
    pub fn delete_logs(&self) -> LogStatus {
        if let Some(dir) = self.lock().dir.clone() {
            for (path, _, _) in log_files(&dir) {
                let _ = fs::remove_file(path);
            }
        }
        self.status()
    }
}

fn append(dir: &Path, result: &RepairResult, retention_days: u16) -> std::io::Result<()> {
    use std::io::Write;
    fs::create_dir_all(dir)?;
    let mut line = serde_json::to_string(result).map_err(std::io::Error::other)?;
    line.push('\n');
    fs::OpenOptions::new().create(true).append(true).open(dir.join(file_name(result.started_unix_ms)))?.write_all(line.as_bytes())?;
    prune(dir, retention_days);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_model::{Outcome, RepairPlanId};

    fn result(end: RepairEnd) -> RepairResult {
        RepairResult {
            plan_id: RepairPlanId("cleanup".into()),
            title: "t".into(),
            target: None,
            end,
            summary: "s".into(),
            before: Vec::new(),
            after: Vec::new(),
            recovery: None,
            undo: None,
            restart_pending: false,
            log: Vec::new(),
            started_unix_ms: 1.7e12,
            duration_ms: 5,
        }
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fp-repair-logs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn declined_elevation_is_remembered_until_a_run_gets_through() {
        let s = Session::default();
        s.record(&result(RepairEnd::NeedsAdmin { reason: "no".into() }));
        assert!(s.admin_declined());
        s.record(&result(RepairEnd::Completed { outcome: Outcome::Failed }));
        assert!(!s.admin_declined());
        assert_eq!(s.history().len(), 2);
    }

    #[test]
    fn logs_are_off_by_default_and_deletable() {
        let dir = temp("toggle");
        let s = Session::default();
        s.set_dir(dir.clone());
        s.record(&result(RepairEnd::Completed { outcome: Outcome::Failed }));
        assert_eq!(s.status().files, 0, "nothing is written while logging is off");
        s.configure(LogConfig { enabled: true, retention_days: 7 });
        s.record(&result(RepairEnd::Completed { outcome: Outcome::Failed }));
        let st = s.status();
        assert_eq!(st.files, 1);
        assert!(st.bytes > 0.0);
        assert_eq!(s.delete_logs().files, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_is_bounded() {
        let s = Session::default();
        for _ in 0..(HISTORY_MAX + 5) {
            s.record(&result(RepairEnd::Cancelled { reason: "c".into() }));
        }
        assert_eq!(s.history().len(), HISTORY_MAX);
    }
}
