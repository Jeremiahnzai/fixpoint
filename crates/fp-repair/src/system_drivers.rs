//! Driver updates on the real host (M7, spec §6.6): matching the source's listings to this
//! PC's devices, the download-and-check run in the elevated helper, and the targets and
//! checks for the install and remove plans. Every candidate goes through
//! `fp_drivers::gate`. Only a package that passed all eight checks can be installed, and the
//! helper checks it again just before installing.

use std::sync::atomic::Ordering;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use fp_drivers::book::{candidate_key, Entry};
use fp_drivers::gate::{self, DeviceFacts, Listing};
use fp_drivers::progress::Meter;
use fp_drivers::version::{version_from_title, Version};
use fp_drivers::Listed;
use fp_model::helper::{HelperEvent, HelperRequest};
use fp_model::{
    CandidateState, DriverCandidate, DriverMessage, DriverSearch, DriverSource, DriverStatus, GateLine, PackageFacts, TrustCheck,
    TrustedSource,
};
use fp_platform::RawDevice;

use crate::host::{ActionSink, HostError, Probe, Target};
use crate::plans::Subject;
use crate::system::SystemHost;
use crate::verify::{ActionReport, CheckState, Reading};

pub(crate) const LOOKUPS_OFF: &str = "Driver lookups are off. Turn them on in Settings, under Network.";

/// What the trust gate needs to know about a device, as the OS reports it now.
pub fn device_facts(raw: &RawDevice) -> DeviceFacts {
    DeviceFacts {
        ids: raw.hardware_ids.iter().chain(&raw.compatible_ids).cloned().collect(),
        version: raw.driver.as_ref().and_then(|d| d.version.clone()),
        date: raw.driver.as_ref().and_then(|d| d.date.clone()),
    }
}

/// The first failed line.
pub fn rejection(lines: &[GateLine]) -> Option<&GateLine> {
    lines.iter().find(|l| l.passed == Some(false))
}

fn rejected(line: &GateLine) -> CandidateState {
    CandidateState::Rejected { check: line.check, reason: line.detail.clone() }
}

fn listing(e: &DriverCandidate, hardware_id: &str) -> Listing {
    Listing { source: e.source.clone(), hardware_id: hardware_id.to_owned(), version: e.listed_version.clone(), date: e.listed_date.clone() }
}

/// Pairs each listing with the devices it's for and runs the listing checks. Returns the
/// candidates and how many listings matched no device on this PC.
pub fn match_listings(source: &DriverSource, listed: &[Listed], devices: &[RawDevice]) -> (Vec<Entry>, u32) {
    let allowed = gate::allowed_sources();
    let mut out = Vec::new();
    let mut unmatched = 0;
    for l in listed {
        let is_for = |d: &&RawDevice| d.hardware_ids.iter().chain(&d.compatible_ids).any(|id| id.eq_ignore_ascii_case(&l.hardware_id));
        let hits: Vec<&RawDevice> = devices.iter().filter(is_for).collect();
        if hits.is_empty() {
            unmatched += 1;
            continue;
        }
        let version = version_from_title(&l.title);
        for raw in hits {
            let dev = fp_engine::devices::device(raw);
            let mut public = DriverCandidate {
                key: candidate_key(&l.update_id, &raw.instance_id),
                device_key: dev.key,
                device_name: dev.name,
                title: l.title.clone(),
                source: source.clone(),
                provider: l.provider.clone(),
                listed_version: version.clone(),
                listed_date: l.date.clone(),
                installed: raw.driver.clone(),
                size_bytes: l.size_bytes,
                state: CandidateState::Found,
                gate: Vec::new(),
                package: None,
            };
            public.gate = gate::check_listing(&allowed, &listing(&public, &l.hardware_id), &device_facts(raw));
            public.state = rejection(&public.gate).map_or(CandidateState::Found, rejected);
            let entry = Entry {
                public,
                update_id: l.update_id.clone(),
                hardware_id: l.hardware_id.clone(),
                instance_id: raw.instance_id.clone(), staging: None, installed_inf: None };
            out.push(entry);
        }
    }
    (out, unmatched)
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

/// Settings → Network lists these (§7.5).
fn trusted_sources(available: bool) -> Vec<TrustedSource> {
    vec![
        TrustedSource {
            name: "Windows Update".into(),
            detail: "Microsoft's driver catalogue, or your organisation's update server when it manages Windows Update. Packages must be signed by Microsoft's Windows Hardware Compatibility Publisher.".into(),
            available,
        },
        TrustedSource {
            name: "Device makers' catalogues".into(),
            detail: "Not in this version. They'll only be added through a signed list that's reviewed in public.".into(),
            available: false,
        },
    ]
}

/// Relays the helper's download-and-check events as [`DriverMessage`]s.
struct CheckSink<'a> {
    emit: &'a mut dyn FnMut(DriverMessage),
    meter: Meter,
    started: Instant,
    gate: Vec<GateLine>,
    staged: Option<(String, PackageFacts)>,
}

impl ActionSink for CheckSink<'_> {
    fn step(&mut self, id: &str) {
        let text = match id {
            "download" => "Downloading from Windows Update",
            "check" => "Checking the package",
            _ => return,
        };
        (self.emit)(DriverMessage::Step { text: text.into() });
    }

    fn progress(&mut self, _percent: Option<f32>, _text: &str) {}

    fn line(&mut self, text: &str) {
        (self.emit)(DriverMessage::Step { text: text.into() });
    }

    fn health(&mut self, _stage: &str, _healthy: Option<bool>, _text: &str) {}

    fn event(&mut self, ev: &HelperEvent) {
        match ev {
            HelperEvent::Bytes { done, total } => {
                let s = self.meter.update(self.started.elapsed().as_secs_f64(), *done, *total);
                (self.emit)(DriverMessage::Bytes { done: s.done, total: s.total, percent: s.percent, bytes_per_s: s.bytes_per_s, eta_s: s.eta_s });
            }
            HelperEvent::Gate { check, passed, detail } => {
                let Some(check) = TrustCheck::from_slug(check) else { return };
                let line = GateLine { check, passed: *passed, detail: detail.clone() };
                self.gate.retain(|l| l.check != check);
                self.gate.push(line.clone());
                (self.emit)(DriverMessage::Gate { line });
            }
            HelperEvent::Staged { staging, inf, version, date, signer, files } => {
                let facts = PackageFacts { inf: inf.clone(), version: version.clone(), date: date.clone(), signer: signer.clone(), files: *files };
                self.staged = Some((staging.clone(), facts));
            }
            _ => {}
        }
    }
}

/// Records the driver store name Windows gives an installed package.
struct InstallSink<'a> {
    inner: &'a mut dyn ActionSink,
    published: Option<String>,
}

impl ActionSink for InstallSink<'_> {
    fn step(&mut self, id: &str) {
        self.inner.step(id);
    }

    fn progress(&mut self, percent: Option<f32>, text: &str) {
        self.inner.progress(percent, text);
    }

    fn line(&mut self, text: &str) {
        self.inner.line(text);
    }

    fn health(&mut self, stage: &str, healthy: Option<bool>, text: &str) {
        self.inner.health(stage, healthy, text);
    }

    fn event(&mut self, ev: &HelperEvent) {
        if let HelperEvent::Published { inf } = ev {
            self.published = Some(inf.clone());
        }
        self.inner.event(ev);
    }
}

impl SystemHost {
    /// Settings → Network: "allow driver lookups" (off by default).
    pub fn set_driver_lookups(&self, allowed: bool) {
        self.lookups.store(allowed, Ordering::Relaxed);
    }

    pub fn driver_status(&self) -> DriverStatus {
        let unavailable = self.catalog.available().err();
        let mut sources = trusted_sources(unavailable.is_none());
        sources.extend(self.firmware_source_entry());
        DriverStatus {
            lookups_allowed: self.lookups.load(Ordering::Relaxed),
            sources,
            unavailable,
            last: self.drivers.search(),
            firmware: self.firmware_status(),
        }
    }

    /// Asks the source which driver updates it has for this PC. Refused while lookups are off.
    pub fn driver_search(&self) -> Result<DriverSearch, String> {
        self.catalog.available()?;
        if !self.lookups.load(Ordering::Relaxed) {
            return Err(LOOKUPS_OFF.into());
        }
        let started = Instant::now();
        let source = self.catalog.source();
        // The source's messages already say what happened ("couldn't be reached while…").
        let listed = self.catalog.search().map_err(|e| e.message().to_owned())?;
        let devices = self.platform.device_probe().devices()?;
        let (entries, unmatched) = match_listings(&source, &listed, &devices);
        self.drivers.replace(source, entries, unmatched, now_ms(), started.elapsed().as_millis() as f64);
        self.drivers.search().ok_or_else(|| "The search result couldn't be kept.".into())
    }

    fn device_for(&self, instance_id: &str) -> Result<RawDevice, String> {
        let devices = self.platform.device_probe().devices()?;
        devices.into_iter().find(|d| d.instance_id == instance_id).ok_or_else(|| "That device isn't connected any more.".into())
    }

    /// Downloads one candidate and checks it, in the elevated helper. Nothing is installed.
    /// Returns the updated candidate and a one-line summary.
    pub fn driver_check(&self, key: &str, emit: &mut dyn FnMut(DriverMessage)) -> Result<(DriverCandidate, String), String> {
        self.catalog.available()?;
        if !self.lookups.load(Ordering::Relaxed) {
            return Err(LOOKUPS_OFF.into());
        }
        let entry = self.drivers.get(key).ok_or("That driver update isn't in the list any more. Search again.")?;
        if entry.public.state == CandidateState::Installed {
            return Err("This update is already installed.".into());
        }
        // The device may have changed since the search (another driver, unplugged).
        let raw = self.device_for(&entry.instance_id)?;
        let first = gate::check_listing(&gate::allowed_sources(), &listing(&entry.public, &entry.hardware_id), &device_facts(&raw));
        if let Some(fail) = rejection(&first).cloned() {
            self.drivers.update(key, |e| {
                e.public.state = rejected(&fail);
                e.public.gate = first;
            });
            return Err(fail.detail);
        }
        emit(DriverMessage::Step { text: "Waiting for administrator permission".into() });
        let req = HelperRequest::DownloadDriver { update_id: entry.update_id.clone(), instance: entry.instance_id.clone() };
        let mut sink = CheckSink { emit, meter: Meter::new(), started: Instant::now(), gate: Vec::new(), staged: None };
        let result = self.runner.run(&req, true, &mut sink);
        let (lines, staged) = (std::mem::take(&mut sink.gate), sink.staged.take());
        let failure = match &result {
            Err(HostError::ElevationDenied) => return Err("Administrator permission was declined, so nothing was downloaded.".into()),
            Err(HostError::Failed(why)) => Some(why.clone()),
            Ok(rep) if !rep.ok => Some(rep.detail.clone()),
            Ok(_) => None,
        };
        let all_passed = lines.len() == TrustCheck::ALL.len() && lines.iter().all(|l| l.passed == Some(true));
        let (state, summary) = match (rejection(&lines), staged.as_ref()) {
            (Some(fail), _) => (rejected(fail), format!("Rejected: {}. Nothing was installed.", fail.detail.trim_end_matches('.'))),
            (None, Some(_)) if all_passed && failure.is_none() => {
                (CandidateState::Verified, "Every check passed. Install it from the Repair Centre; a restore point is made first.".to_owned())
            }
            _ => return Err(failure.unwrap_or_else(|| "The package couldn't be checked, so it wasn't kept.".into())),
        };
        let verified = state == CandidateState::Verified;
        let updated = self
            .drivers
            .update(key, |e| {
                e.public.gate = lines;
                e.public.state = state;
                e.public.package = staged.as_ref().filter(|_| verified).map(|(_, f)| f.clone());
                e.staging = staged.filter(|_| verified).map(|(s, _)| s);
            })
            .ok_or("That driver update isn't in the list any more.")?;
        Ok((updated, summary))
    }

    /// Verified updates the Repair Centre offers, as (candidate key, reason).
    pub(crate) fn verified_drivers(&self) -> Vec<(String, String)> {
        self.drivers
            .entries()
            .into_iter()
            .filter(|e| e.public.state == CandidateState::Verified && e.staging.is_some())
            .map(|e| (e.public.key.clone(), format!("A newer driver for {} passed every trust check.", e.public.device_name)))
            .collect()
    }

    fn driver_label(c: &DriverCandidate, version: &str) -> String {
        let who = c.provider.as_deref().map(str::trim).filter(|p| !p.is_empty()).unwrap_or("the");
        format!("{who} driver {version} for {}", c.device_name)
    }

    pub(crate) fn resolve_update(&self, key: &str) -> Result<Target, String> {
        let e = self.drivers.get(key).ok_or("That driver update isn't in the list any more. Search again in Drivers.")?;
        let (Some(staging), Some(pkg), CandidateState::Verified) = (e.staging.clone(), e.public.package.clone(), &e.public.state) else {
            return Err("This update hasn't passed every trust check yet. Use Download & check in Drivers first.".into());
        };
        let raw = self.device_for(&e.instance_id)?;
        Ok(Target {
            subject: Subject { label: Self::driver_label(&e.public, &pkg.version), elevated: true },
            action: HelperRequest::InstallDriver { staging, instance: e.instance_id.clone(), inf: pkg.inf, version: pkg.version.clone() },
            probe: Probe::Driver { device_key: fp_engine::devices::key(&raw.instance_id), candidate_key: key.into(), version: pkg.version },
        })
    }

    pub(crate) fn resolve_remove(&self, key: &str) -> Result<Target, String> {
        let e = self.drivers.get(key).ok_or("FixPoint only removes driver updates it installed this session.")?;
        let inf = e.installed_inf.clone().ok_or("FixPoint didn't record which driver package this update added, so it can't remove it. Use the restore point instead.")?;
        let version = e.public.package.as_ref().map(|p| p.version.clone()).or_else(|| e.public.listed_version.clone()).unwrap_or_default();
        Ok(Target {
            subject: Subject { label: Self::driver_label(&e.public, &version), elevated: true },
            action: HelperRequest::RemoveDriver { inf: inf.clone() },
            probe: Probe::DriverGone { device_key: e.public.device_key.clone(), inf },
        })
    }

    fn raw_by_key(&self, device_key: &str) -> Result<Option<RawDevice>, String> {
        let devices = self.platform.device_probe().devices()?;
        Ok(devices.into_iter().find(|d| fp_engine::devices::key(&d.instance_id) == device_key))
    }

    /// Passes when the device runs `version`. A pass marks the candidate installed.
    pub(crate) fn read_driver(&self, device_key: &str, candidate_key: &str, version: &str) -> Reading {
        let (signal, src) = ("Installed driver", "Operating system device list");
        let raw = match self.raw_by_key(device_key) {
            Ok(Some(r)) => r,
            Ok(None) => return Reading::unknown(signal, "The device wasn't found", src),
            Err(e) => return Reading::unknown(signal, e, src),
        };
        let Some(current) = raw.driver.as_ref().and_then(|d| d.version.clone()) else {
            return Reading::unknown(signal, "Windows doesn't report a driver version for this device", src);
        };
        let same = Version::parse(&current).is_some_and(|c| Some(c) == Version::parse(version));
        if same {
            self.drivers.update(candidate_key, |e| {
                e.public.state = CandidateState::Installed;
                e.staging = None;
                if e.installed_inf.is_none() {
                    e.installed_inf = raw.inf_name.clone().filter(|i| fp_model::helper::is_published_inf(i));
                }
            });
        }
        let state = if same { CheckState::Pass } else { CheckState::Fail };
        Reading::new(state, signal, format!("Version {current}"), src).with_threshold(format!("Version {version}"))
    }

    /// Passes when the device no longer uses `inf`. A pass returns the candidate to "found".
    pub(crate) fn read_driver_gone(&self, device_key: &str, inf: &str) -> Reading {
        let (signal, src) = ("Driver package in use", "Operating system device list");
        let raw = match self.raw_by_key(device_key) {
            Ok(Some(r)) => r,
            Ok(None) => return Reading::unknown(signal, "The device wasn't found", src),
            Err(e) => return Reading::unknown(signal, e, src),
        };
        let Some(current) = raw.inf_name.clone() else {
            return Reading::unknown(signal, "Windows doesn't report which driver package the device uses", src);
        };
        let gone = !current.eq_ignore_ascii_case(inf);
        if gone {
            for e in self.drivers.entries().into_iter().filter(|e| e.installed_inf.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(inf))) {
                self.drivers.update(&e.public.key, |e| {
                    e.public.state = CandidateState::Found;
                    e.public.package = None;
                    e.installed_inf = None;
                });
            }
        }
        let observed = raw.driver.as_ref().and_then(|d| d.version.clone()).map_or(current.clone(), |v| format!("{current} (version {v})"));
        Reading::new(if gone { CheckState::Pass } else { CheckState::Fail }, signal, observed, src).with_threshold(format!("Not {inf}"))
    }

    /// Runs an install and records the driver store name Windows gave the package.
    pub(crate) fn run_install(&self, action: &HelperRequest, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        let HelperRequest::InstallDriver { staging, .. } = action else { return self.runner.run(action, true, sink) };
        let mut wrap = InstallSink { inner: sink, published: None };
        let report = self.runner.run(action, true, &mut wrap)?;
        if let Some(inf) = wrap.published {
            if let Some(e) = self.drivers.entries().into_iter().find(|e| e.staging.as_deref() == Some(staging.as_str())) {
                self.drivers.update(&e.public.key, |e| {
                    e.installed_inf = Some(inf);
                    e.staging = None;
                });
            }
        }
        Ok(report)
    }
}
