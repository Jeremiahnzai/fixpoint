//! The session's driver candidates, in memory only (H1). The UI sees [`DriverCandidate`];
//! the update ID, the device's instance ID and the staging folder stay here.

use std::sync::Mutex;

use fp_model::{CandidateState, DriverCandidate, DriverSearch, DriverSource};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub public: DriverCandidate,
    pub update_id: String,
    /// The hardware ID the source listed the update for.
    pub hardware_id: String,
    /// The OS device instance ID; never leaves Rust.
    pub instance_id: String,
    /// The protected folder the verified package waits in.
    pub staging: Option<String>,
    /// The driver store name (`oemNN.inf`) once it's installed, for undo.
    pub installed_inf: Option<String>,
}

/// An opaque, stable key for one update on one device.
pub fn candidate_key(update_id: &str, instance_id: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in update_id.bytes().chain([b'|']).chain(instance_id.bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("d{h:016x}")
}

#[derive(Debug, Clone, PartialEq)]
struct Meta {
    source: DriverSource,
    unmatched: u32,
    searched_unix_ms: f64,
    duration_ms: f64,
}

#[derive(Default)]
pub struct DriverBook {
    inner: Mutex<(Vec<Entry>, Option<Meta>)>,
}

impl DriverBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the list with a new search. A candidate that was already verified or
    /// installed this session keeps that state.
    pub fn replace(&self, source: DriverSource, mut entries: Vec<Entry>, unmatched: u32, searched_unix_ms: f64, duration_ms: f64) {
        let Ok(mut g) = self.inner.lock() else { return };
        for e in &mut entries {
            if let Some(old) = g.0.iter().find(|o| o.public.key == e.public.key) {
                if matches!(old.public.state, CandidateState::Verified | CandidateState::Installed) {
                    e.public.state = old.public.state.clone();
                    e.public.gate = old.public.gate.clone();
                    e.public.package = old.public.package.clone();
                    e.staging = old.staging.clone();
                    e.installed_inf = old.installed_inf.clone();
                }
            }
        }
        // Installed entries Windows no longer lists still need to be undoable.
        let kept: Vec<Entry> = g
            .0
            .iter()
            .filter(|o| o.public.state == CandidateState::Installed && !entries.iter().any(|e| e.public.key == o.public.key))
            .cloned()
            .collect();
        entries.extend(kept);
        *g = (entries, Some(Meta { source, unmatched, searched_unix_ms, duration_ms }));
    }

    pub fn get(&self, key: &str) -> Option<Entry> {
        self.inner.lock().ok()?.0.iter().find(|e| e.public.key == key).cloned()
    }

    /// Applies `f` to one entry; returns the updated public view.
    pub fn update(&self, key: &str, f: impl FnOnce(&mut Entry)) -> Option<DriverCandidate> {
        let mut g = self.inner.lock().ok()?;
        let e = g.0.iter_mut().find(|e| e.public.key == key)?;
        f(e);
        Some(e.public.clone())
    }

    pub fn entries(&self) -> Vec<Entry> {
        self.inner.lock().map(|g| g.0.clone()).unwrap_or_default()
    }

    /// The last search as the UI shows it, with current states.
    pub fn search(&self) -> Option<DriverSearch> {
        let g = self.inner.lock().ok()?;
        let m = g.1.clone()?;
        Some(DriverSearch {
            source: m.source,
            candidates: g.0.iter().map(|e| e.public.clone()).collect(),
            unmatched: m.unmatched,
            searched_unix_ms: m.searched_unix_ms,
            duration_ms: m.duration_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(update: &str, state: CandidateState) -> Entry {
        let key = candidate_key(update, r"PCI\X\1");
        Entry {
            public: DriverCandidate {
                key,
                device_key: "k".into(),
                device_name: "Device".into(),
                title: "T".into(),
                source: DriverSource::WindowsUpdate,
                provider: None,
                listed_version: None,
                listed_date: None,
                installed: None,
                size_bytes: None,
                state,
                gate: Vec::new(),
                package: None,
            },
            update_id: update.into(),
            hardware_id: r"pci\x".into(),
            instance_id: r"PCI\X\1".into(),
            staging: None,
            installed_inf: None,
        }
    }

    #[test]
    fn keys_are_opaque_and_stable() {
        let k = candidate_key("fac1fb01-e980-48a1-9e36-53f80abed5fc", r"SWC\VID_056A&PID_F004\1");
        assert_eq!(k, candidate_key("fac1fb01-e980-48a1-9e36-53f80abed5fc", r"SWC\VID_056A&PID_F004\1"));
        assert!(k.starts_with('d') && k.len() == 17 && !k.contains("VID"));
    }

    #[test]
    fn a_new_search_keeps_verified_and_installed_state() {
        let book = DriverBook::new();
        let mut verified = entry("a", CandidateState::Verified);
        verified.staging = Some("FixPoint-0000000000000001".into());
        let installed = entry("b", CandidateState::Installed);
        book.replace(DriverSource::WindowsUpdate, vec![verified, installed], 0, 1.0, 2.0);

        book.replace(DriverSource::WindowsUpdate, vec![entry("a", CandidateState::Found), entry("c", CandidateState::Found)], 3, 4.0, 5.0);
        let s = book.search().unwrap();
        assert_eq!(s.unmatched, 3);
        assert_eq!(s.candidates.len(), 3, "the installed one stays so it can be undone");
        let a = book.get(&candidate_key("a", r"PCI\X\1")).unwrap();
        assert_eq!(a.public.state, CandidateState::Verified);
        assert_eq!(a.staging.as_deref(), Some("FixPoint-0000000000000001"));
    }
}
