//! The Running table, shared by every OS adapter: sysinfo lists processes, and each OS
//! plugs in how to classify them, which ones must never be ended, and publisher lookup.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use fp_model::{Availability, EndOutcome, EndPolicy, ProcessInfo, ProcessKind};
use sysinfo::{
    CpuRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, Signal, System,
    UpdateKind,
};

use crate::ProcessLister;

/// One process as read from the OS, before classification.
pub(crate) struct Raw {
    pub pid: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub exe: Option<PathBuf>,
    /// Share of the whole machine, 0–100.
    pub cpu: f32,
    pub memory: u64,
    pub started: u64,
}

/// What the version resource (or the OS equivalent) says about an executable.
#[derive(Clone)]
pub(crate) struct FileInfo {
    pub publisher: Availability<String>,
    pub description: Option<String>,
}

/// The OS-specific parts of the process list.
pub(crate) trait ProcessHooks: Send {
    /// Called once per list, before any row is classified.
    fn begin(&mut self, _raws: &[Raw]) {}
    fn classify(&mut self, raw: &Raw) -> ProcessKind;
    /// Why a non-system process must not be ended (shell components, OS services).
    fn protected(&self, raw: &Raw, kind: ProcessKind) -> Option<String>;
    fn file_info(&mut self, exe: &Path) -> FileInfo;
    /// Shown instead of "End task" for system processes.
    fn system_reason(&self) -> &'static str;
}

pub(crate) struct SysinfoLister<H> {
    sys: Result<System, String>,
    hooks: H,
    files: HashMap<PathBuf, FileInfo>,
    me: u32,
}

/// Bound on cached version-info lookups (one per distinct executable path).
const FILE_CACHE_MAX: usize = 4096;
/// How long "End task" waits for the process to disappear before saying it's still running.
#[cfg_attr(target_os = "macos", allow(dead_code))] // read-only on macOS
const END_WAIT: Duration = Duration::from_secs(3);

fn blocked(reason: impl Into<String>) -> EndPolicy {
    EndPolicy::Blocked { reason: reason.into() }
}

impl<H: ProcessHooks> SysinfoLister<H> {
    pub(crate) fn new(hooks: H) -> Self {
        // The CPU list is needed to turn per-process CPU into a share of the whole machine.
        let sys = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()))
            .map_err(|e| format!("The process list couldn't be opened: {e}"));
        Self { sys, hooks, files: HashMap::new(), me: std::process::id() }
    }

    fn refresh(&mut self) -> Result<Vec<Raw>, String> {
        let sys = match &mut self.sys {
            Ok(sys) => sys,
            Err(e) => return Err(e.clone()),
        };
        let kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet);
        let _ = sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        // sysinfo reports CPU per core (a busy 8-core process can show 800 %).
        let cores = sys.cpus().len().max(1) as f32;
        Ok(sys
            .processes()
            .iter()
            .map(|(pid, p)| Raw {
                pid: pid.as_u32(),
                parent: p.parent().map(Pid::as_u32),
                name: p.name().to_string_lossy().into_owned(),
                exe: p.exe().map(Path::to_path_buf),
                cpu: p.cpu_usage() / cores,
                memory: p.memory(),
                started: p.start_time(),
            })
            .collect())
    }

    fn file_info(&mut self, path: &Path) -> FileInfo {
        if let Some(found) = self.files.get(path) {
            return found.clone();
        }
        if self.files.len() >= FILE_CACHE_MAX {
            self.files.clear();
        }
        let info = self.hooks.file_info(path);
        self.files.insert(path.to_path_buf(), info.clone());
        info
    }

    fn row(&mut self, raw: &Raw, ours: &HashSet<u32>) -> ProcessInfo {
        let kind = self.hooks.classify(raw);
        let end = if ours.contains(&raw.pid) {
            blocked("This is part of FixPoint")
        } else if kind == ProcessKind::System {
            blocked(self.hooks.system_reason())
        } else if let Some(reason) = self.hooks.protected(raw, kind) {
            blocked(reason)
        } else if raw.exe.is_none() {
            blocked("FixPoint can't see which program this is, so it won't end it")
        } else {
            EndPolicy::Allowed
        };
        let info = match &raw.exe {
            Some(path) => self.file_info(path),
            None => FileInfo {
                publisher: Availability::not_supported("The program file isn't visible to FixPoint"),
                description: None,
            },
        };
        ProcessInfo {
            pid: raw.pid,
            name: raw.name.clone(),
            description: info.description,
            exe_path: raw.exe.as_ref().map(|p| p.to_string_lossy().into_owned()),
            kind,
            cpu_tenths: (raw.cpu * 10.0).round().clamp(0.0, 1000.0) as u32,
            memory_tenth_mib: (raw.memory as f64 / 104_857.6).round().min(f64::from(u32::MAX)) as u32,
            started_unix_s: u32::try_from(raw.started).ok().filter(|s| *s > 0),
            publisher: info.publisher,
            end,
        }
    }

    /// End `pid` if it's still the process the user saw and it's allowed, then verify (H7).
    #[cfg_attr(target_os = "macos", allow(dead_code))] // read-only on macOS
    pub(crate) fn end(&mut self, pid: u32, started_unix_s: Option<u32>) -> EndOutcome {
        let rows = match self.list() {
            Ok(rows) => rows,
            Err(reason) => return EndOutcome::Refused { reason },
        };
        let Some(row) = rows.into_iter().find(|r| r.pid == pid) else {
            return EndOutcome::NotRunning;
        };
        if started_unix_s.is_some() && row.started_unix_s != started_unix_s {
            return EndOutcome::NotRunning;
        }
        if let EndPolicy::Blocked { reason } = row.end {
            return EndOutcome::Refused { reason };
        }
        let Ok(sys) = &mut self.sys else {
            return EndOutcome::NotRunning;
        };
        let target = Pid::from_u32(pid);
        let sent = match sys.process(target) {
            // Ask politely where the OS supports it (SIGTERM); Windows only has terminate.
            Some(p) => p.kill_with(Signal::Term).unwrap_or_else(|| p.kill()),
            None => return EndOutcome::NotRunning,
        };
        if !sent {
            return EndOutcome::AccessDenied;
        }
        let step = Duration::from_millis(100);
        let mut waited = Duration::ZERO;
        while waited < END_WAIT {
            std::thread::sleep(step);
            waited += step;
            let _ = sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[target]),
                true,
                ProcessRefreshKind::nothing(),
            );
            if sys.process(target).is_none() {
                return EndOutcome::Ended;
            }
        }
        EndOutcome::StillRunning
    }
}

impl<H: ProcessHooks> ProcessLister for SysinfoLister<H> {
    fn prime(&mut self) {
        let _ = self.refresh();
    }

    fn list(&mut self) -> Result<Vec<ProcessInfo>, String> {
        let raws = self.refresh()?;
        if raws.is_empty() {
            return Err("The process list came back empty".into());
        }
        self.hooks.begin(&raws);
        let ours = own_tree(&raws, self.me);
        Ok(raws.iter().map(|raw| self.row(raw, &ours)).collect())
    }
}

/// FixPoint and its helpers (the WebView2 processes are children and grandchildren).
pub(crate) fn own_tree(raws: &[Raw], me: u32) -> HashSet<u32> {
    let parent: HashMap<u32, Option<u32>> = raws.iter().map(|r| (r.pid, r.parent)).collect();
    raws.iter()
        .filter(|r| {
            let mut current = Some(r.pid);
            // Bounded walk: pids get reused, so parent chains can loop.
            for _ in 0..4 {
                match current {
                    Some(p) if p == me => return true,
                    Some(p) => current = parent.get(&p).copied().flatten(),
                    None => return false,
                }
            }
            false
        })
        .map(|r| r.pid)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(pid: u32, parent: Option<u32>) -> Raw {
        Raw { pid, parent, name: format!("p{pid}"), exe: None, cpu: 0.0, memory: 0, started: 0 }
    }

    #[test]
    fn own_tree_covers_children_and_grandchildren_only() {
        let raws = [raw(1, None), raw(10, Some(1)), raw(11, Some(10)), raw(12, Some(11)), raw(20, Some(1)), raw(30, Some(30))];
        let ours = own_tree(&raws, 10);
        assert_eq!(ours, HashSet::from([10, 11, 12]));
        assert!(!ours.contains(&30), "a self-parented pid must not loop forever");
    }

    /// Lists the real machine's processes: the test runner itself is there and protected.
    #[test]
    fn lists_this_machine_and_protects_itself() {
        let mut lister = crate::native().process_lister();
        lister.prime();
        let rows = lister.list().expect("process list");
        assert!(rows.len() > 5);
        let me = rows.iter().find(|r| r.pid == std::process::id()).expect("own process listed");
        assert_eq!(me.end, blocked("This is part of FixPoint"));
        assert!(rows.iter().all(|r| r.cpu_tenths <= 1000));
        assert!(rows.iter().filter(|r| r.kind == ProcessKind::System).all(|r| r.end != EndPolicy::Allowed));
    }

    #[test]
    fn refuses_to_end_itself_and_reports_gone_pids() {
        let platform = crate::native();
        assert!(matches!(platform.end_process(std::process::id(), None), EndOutcome::Refused { .. }));
        let gone = platform.end_process(u32::MAX - 1, None);
        if cfg!(target_os = "macos") {
            // Read-only on macOS: every request is refused before any lookup.
            assert!(matches!(gone, EndOutcome::Refused { .. }), "{gone:?}");
        } else {
            assert_eq!(gone, EndOutcome::NotRunning);
        }
    }
}
