//! Opt-in screen time (spec M3, H9): which executable is in front, counted per second.
//!
//! Only executable names and seconds are stored. In memory by default; with persistence
//! on, one small JSON file per day (`usage-YYYY-MM-DD.json`), deleted after the retention
//! period or when the user clears the data.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use fp_model::{AppUsage, LocalDate, TrackingSupport, UsageConfig, UsageRange, UsageStatus, UsageSummary};
use fp_platform::ForegroundProbe;
use serde::{Deserialize, Serialize};

/// Apps recorded per day at most; keeps each file small whatever happens.
const MAX_APPS_PER_DAY: usize = 500;
/// Write the day's file every minute of tracking (and when tracking stops or the app exits).
const SAVE_EVERY_TICKS: u32 = 60;
const FILE_PREFIX: &str = "usage-";

type Days = BTreeMap<LocalDate, HashMap<String, u32>>;

#[derive(Serialize, Deserialize)]
struct DayFile {
    version: u32,
    date: String,
    /// Executable name → seconds in front. Nothing else is stored.
    apps: HashMap<String, u32>,
}

pub struct UsageTracker {
    inner: Arc<Inner>,
}

struct Inner {
    state: Mutex<State>,
    wake: Condvar,
    tick: Duration,
    today: fn() -> LocalDate,
}

struct State {
    config: UsageConfig,
    support: TrackingSupport,
    /// `None` while the tracking thread holds it.
    probe: Option<Box<dyn ForegroundProbe>>,
    running: bool,
    days: Days,
    /// Folder for daily files; `None` means persistence isn't possible.
    dir: Option<PathBuf>,
    /// Files were merged into memory (done once, the first time persistence is on).
    loaded: bool,
    dirty: BTreeSet<LocalDate>,
    ticks_since_save: u32,
}

impl State {
    fn should_run(&self) -> bool {
        self.config.enabled && self.support == TrackingSupport::Supported
    }

    fn record(&mut self, day: LocalDate, exe: String, seconds: u32) {
        let apps = self.days.entry(day).or_default();
        if apps.len() >= MAX_APPS_PER_DAY && !apps.contains_key(&exe) {
            return;
        }
        let total = apps.entry(exe).or_insert(0);
        *total = total.saturating_add(seconds);
        self.dirty.insert(day);
    }

    fn save_dirty(&mut self) {
        let (Some(dir), true) = (&self.dir, self.config.persist) else {
            return;
        };
        for day in std::mem::take(&mut self.dirty) {
            if let Some(apps) = self.days.get(&day) {
                let _ = write_day(dir, day, apps);
            }
        }
        self.ticks_since_save = 0;
    }

    fn prune(&mut self, today: LocalDate) {
        let oldest = today.add_days(1 - i64::from(self.config.retention_days));
        self.days.retain(|day, _| *day >= oldest);
        if let Some(dir) = &self.dir {
            for (day, path) in day_files(dir) {
                if day < oldest {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

fn lock(inner: &Inner) -> MutexGuard<'_, State> {
    inner.state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn day_path(dir: &Path, day: LocalDate) -> PathBuf {
    dir.join(format!("{FILE_PREFIX}{day}.json"))
}

fn day_files(dir: &Path) -> Vec<(LocalDate, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let date = name.strip_prefix(FILE_PREFIX)?.strip_suffix(".json")?;
            Some((LocalDate::parse(date)?, e.path()))
        })
        .collect()
}

fn write_day(dir: &Path, day: LocalDate, apps: &HashMap<String, u32>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let doc = DayFile { version: 1, date: day.to_string(), apps: apps.clone() };
    let json = serde_json::to_vec(&doc).map_err(std::io::Error::other)?;
    let tmp = dir.join(format!(".{FILE_PREFIX}{day}.tmp"));
    fs::write(&tmp, json)?;
    fs::rename(tmp, day_path(dir, day))
}

fn read_day(path: &Path) -> Option<HashMap<String, u32>> {
    let doc: DayFile = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    Some(doc.apps)
}

impl UsageTracker {
    /// `dir`: where daily files go if the user turns persistence on.
    pub fn new(probe: Box<dyn ForegroundProbe>, dir: Option<PathBuf>, today: fn() -> LocalDate, tick: Duration) -> Self {
        let support = probe.support();
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State {
                    config: UsageConfig::default(),
                    support,
                    probe: Some(probe),
                    running: false,
                    days: Days::new(),
                    dir,
                    loaded: false,
                    dirty: BTreeSet::new(),
                    ticks_since_save: 0,
                }),
                wake: Condvar::new(),
                tick,
                today,
            }),
        }
    }

    /// Where daily files go; known only once the app has resolved its data folder.
    pub fn set_dir(&self, dir: PathBuf) {
        lock(&self.inner).dir = Some(dir);
    }

    pub fn status(&self) -> UsageStatus {
        let st = lock(&self.inner);
        UsageStatus { support: st.support.clone(), config: st.config, active: st.running }
    }

    /// Apply the user's settings: start or stop tracking, load or keep files, prune.
    pub fn configure(&self, config: UsageConfig) -> UsageStatus {
        let today = (self.inner.today)();
        {
            let mut st = lock(&self.inner);
            st.config = config.normalized();
            if st.config.persist && !st.loaded {
                if let Some(dir) = st.dir.clone() {
                    for (day, path) in day_files(&dir) {
                        for (exe, secs) in read_day(&path).unwrap_or_default() {
                            st.record(day, exe, secs);
                        }
                    }
                    st.dirty.clear(); // just read from disk
                }
                st.loaded = true;
            }
            st.prune(today);
            if st.config.persist {
                st.dirty.insert(today);
                st.save_dirty();
            }
            if st.should_run() {
                self.ensure_running(&mut st);
            } else {
                self.inner.wake.notify_all();
            }
        }
        self.status()
    }

    pub fn summary(&self, range: UsageRange) -> UsageSummary {
        let today = (self.inner.today)();
        let first = match range {
            UsageRange::Today => today,
            UsageRange::Week => today.add_days(-6),
        };
        let st = lock(&self.inner);
        let mut totals: HashMap<&str, u32> = HashMap::new();
        let mut days_with_data = 0;
        for apps in st.days.range(first..=today).map(|(_, apps)| apps) {
            if !apps.is_empty() {
                days_with_data += 1;
            }
            for (exe, secs) in apps {
                let t = totals.entry(exe.as_str()).or_insert(0);
                *t = t.saturating_add(*secs);
            }
        }
        let mut apps: Vec<AppUsage> =
            totals.into_iter().map(|(exe, seconds)| AppUsage { exe: exe.to_owned(), seconds }).collect();
        apps.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.exe.cmp(&b.exe)));
        let total_seconds = apps.iter().fold(0u32, |sum, a| sum.saturating_add(a.seconds));
        UsageSummary { range, apps, total_seconds, days_with_data }
    }

    /// The last day each program (lowercase file name) was in front, from what's recorded,
    /// and whether tracking is on. Feeds Cleanup's "last used" (day precision).
    pub fn last_seen(&self) -> (bool, HashMap<String, LocalDate>) {
        let st = lock(&self.inner);
        let mut seen = HashMap::new();
        for (day, apps) in &st.days {
            for exe in apps.keys() {
                seen.insert(exe.to_lowercase(), *day); // days are in order: the last one wins
            }
        }
        (st.config.enabled, seen)
    }

    /// Forget everything: memory and every daily file.
    pub fn clear(&self) {
        let mut st = lock(&self.inner);
        st.days.clear();
        st.dirty.clear();
        if let Some(dir) = &st.dir {
            for (_, path) in day_files(dir) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// Write unsaved minutes now (app exit).
    pub fn flush(&self) {
        lock(&self.inner).save_dirty();
    }

    fn ensure_running(&self, st: &mut State) {
        if st.running || st.probe.is_none() {
            return;
        }
        st.running = true;
        let inner = Arc::clone(&self.inner);
        if thread::Builder::new().name("fp-screen-time".into()).spawn(move || run(&inner)).is_err() {
            st.running = false;
        }
    }
}

fn run(inner: &Inner) {
    // Separate statement: the guard must be released before the `else` locks again.
    let taken = lock(inner).probe.take();
    let Some(mut probe) = taken else {
        lock(inner).running = false;
        return;
    };
    loop {
        let st = lock(inner);
        let (mut st, _) = inner
            .wake
            .wait_timeout_while(st, inner.tick, |s| s.should_run())
            .unwrap_or_else(PoisonError::into_inner);
        if !st.should_run() {
            st.save_dirty();
            st.probe = Some(probe);
            st.running = false;
            return;
        }
        drop(st);

        let exe = probe.foreground_exe();
        let today = (inner.today)();

        let mut st = lock(inner);
        if let Some(exe) = exe {
            st.record(today, exe, 1);
        }
        st.ticks_since_save += 1;
        if st.ticks_since_save >= SAVE_EVERY_TICKS {
            st.save_dirty();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::test_support::eventually;
    use fp_platform::mock::MockProbe;

    fn today() -> LocalDate {
        LocalDate::new(2026, 12, 11)
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fp-usage-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn tracker(names: &[Option<&str>], dir: Option<PathBuf>) -> UsageTracker {
        let names = names.iter().map(|n| n.map(str::to_owned)).collect();
        UsageTracker::new(Box::new(MockProbe::new(names)), dir, today, Duration::from_millis(5))
    }

    const ON: UsageConfig = UsageConfig { enabled: true, persist: false, retention_days: 7 };

    #[test]
    fn records_nothing_until_enabled() {
        let t = tracker(&[Some("code.exe")], None);
        thread::sleep(Duration::from_millis(30));
        assert!(t.summary(UsageRange::Today).apps.is_empty());
        assert!(!t.status().active);
    }

    #[test]
    fn counts_seconds_per_executable_and_stops_when_disabled() {
        let t = tracker(&[Some("code.exe"), Some("code.exe"), None, Some("chrome.exe")], None);
        assert!(t.configure(ON).active);
        eventually("some time recorded", || t.summary(UsageRange::Today).total_seconds >= 6);
        let s = t.configure(UsageConfig { enabled: false, ..ON });
        eventually("stopped", || !t.status().active);
        assert!(!s.config.enabled);
        let summary = t.summary(UsageRange::Today);
        assert_eq!(summary.apps[0].exe, "code.exe", "most used first");
        let frozen = summary.total_seconds;
        thread::sleep(Duration::from_millis(30));
        assert_eq!(t.summary(UsageRange::Today).total_seconds, frozen, "recorded while off");
        let (enabled, seen) = t.last_seen();
        assert!(!enabled);
        assert_eq!(seen.get("code.exe"), Some(&today()));
    }

    #[test]
    fn persists_names_and_seconds_only_and_clears() {
        let dir = temp_dir("persist");
        let t = tracker(&[Some("code.exe")], Some(dir.clone()));
        t.configure(UsageConfig { persist: true, ..ON });
        eventually("time recorded", || t.summary(UsageRange::Today).total_seconds >= 3);
        t.configure(UsageConfig { enabled: false, persist: true, retention_days: 7 });
        eventually("stopped", || !t.status().active);
        let file = day_path(&dir, today());
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys.len(), 3);
        assert!(json["apps"]["code.exe"].as_u64().unwrap() >= 3);

        let reloaded = tracker(&[], Some(dir.clone()));
        reloaded.configure(UsageConfig { enabled: false, persist: true, retention_days: 7 });
        assert!(reloaded.summary(UsageRange::Today).total_seconds >= 3, "loaded from disk");

        reloaded.clear();
        assert!(day_files(&dir).is_empty());
        assert_eq!(reloaded.summary(UsageRange::Week).total_seconds, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn retention_deletes_old_days_and_week_covers_seven_days() {
        let dir = temp_dir("retention");
        let apps = HashMap::from([("old.exe".to_owned(), 100)]);
        write_day(&dir, today().add_days(-20), &apps).unwrap();
        write_day(&dir, today().add_days(-6), &HashMap::from([("week.exe".to_owned(), 50)])).unwrap();
        write_day(&dir, today().add_days(-7), &HashMap::from([("eight.exe".to_owned(), 10)])).unwrap();
        let t = tracker(&[], Some(dir.clone()));
        t.configure(UsageConfig { enabled: false, persist: true, retention_days: 14 });
        assert!(!day_path(&dir, today().add_days(-20)).exists(), "older than 14 days");
        let week = t.summary(UsageRange::Week);
        assert_eq!(week.apps, vec![AppUsage { exe: "week.exe".into(), seconds: 50 }]);
        assert_eq!(week.days_with_data, 1);
        let _ = fs::remove_dir_all(dir);
    }
}
