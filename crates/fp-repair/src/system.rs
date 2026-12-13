//! The real host: targets and diagnostics come from the platform adapters (the same
//! readings the scan uses), and actions go through `fp-helper`.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use fp_drivers::book::DriverBook;
use fp_drivers::{Catalog, NoCatalog};

use fp_engine::EngineConfig;
use fp_model::helper::{startup_is_protected, HelperRequest};
use fp_model::{Availability, DeviceState, PlanKind};
use fp_platform::{
    Connectivity, FirmwareSource, Platform, RunState, ServiceRole, StartType, StartupItem, StartupSwitch,
};

use crate::host::{ActionSink, HostError, Probe, RepairHost, Target};
use crate::plans::Subject;
use crate::verify::{ActionReport, CheckState, Reading};

/// Runs `fp-helper` (elevated or not) and relays its events.
pub trait HelperRunner: Send + Sync {
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError>;
}

/// An opaque key for a startup entry: FNV-1a of where it's registered.
pub fn startup_key(sw: &StartupSwitch) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let text = format!("{}|{}|{}", sw.machine, sw.sub, sw.value);
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("s{h:016x}")
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

fn gb(bytes: f64) -> String {
    let v = bytes / GIB;
    if v < 100.0 {
        format!("{v:.1} GB")
    } else {
        format!("{v:.0} GB")
    }
}

fn why<T>(a: &Availability<T>) -> String {
    match a {
        Availability::Value(_) => String::new(),
        Availability::NotSupported { reason } => reason.clone(),
        Availability::PermissionRequired => "Needs administrator permission to read".into(),
        Availability::Error(e) => e.clone(),
    }
}

pub struct SystemHost {
    pub(crate) platform: Arc<dyn Platform>,
    cfg: EngineConfig,
    pub(crate) runner: Box<dyn HelperRunner>,
    /// Repairs are Windows-only in v1; tests can switch this on with a mock platform.
    supported: bool,
    /// Startup entries seen this session, so one switched off can be found again to undo.
    startup: Mutex<HashMap<String, StartupItem>>,
    /// This session's driver update candidates (M7).
    pub(crate) drivers: Arc<DriverBook>,
    pub(crate) catalog: Box<dyn Catalog>,
    /// Settings → Network → "allow driver lookups"; off until the app applies the setting.
    pub(crate) lookups: AtomicBool,
    /// fwupd on Linux; `None` where the OS has no firmware source FixPoint asks.
    pub(crate) firmware: Option<Box<dyn FirmwareSource>>,
    /// This session's last firmware search (memory only, H1).
    pub(crate) firmware_last: Mutex<Option<fp_model::FirmwareSearch>>,
}

impl SystemHost {
    pub fn new(platform: Arc<dyn Platform>, runner: Box<dyn HelperRunner>) -> Self {
        Self::with_support(platform, runner, cfg!(windows))
    }

    /// `supported: false` makes every repair unavailable with a reason (non-Windows).
    pub fn with_support(platform: Arc<dyn Platform>, runner: Box<dyn HelperRunner>, supported: bool) -> Self {
        let catalog: Box<dyn Catalog> = if supported { fp_drivers::default_catalog() } else { Box::new(NoCatalog) };
        Self {
            platform,
            cfg: EngineConfig::embedded(),
            runner,
            supported,
            startup: Mutex::new(HashMap::new()),
            drivers: Arc::new(DriverBook::new()),
            catalog,
            lookups: AtomicBool::new(false),
            firmware: fp_platform::native_firmware(),
            firmware_last: Mutex::new(None),
        }
    }

    /// Uses `firmware` as the firmware source, or none (tests).
    pub fn with_firmware(mut self, firmware: Option<Box<dyn FirmwareSource>>) -> Self {
        self.firmware = firmware;
        self
    }

    /// Uses `catalog` as the driver source (tests).
    pub fn with_catalog(mut self, catalog: Box<dyn Catalog>) -> Self {
        self.catalog = catalog;
        self
    }

    /// The session's driver candidates, for the device list's update states.
    pub fn driver_book(&self) -> Arc<DriverBook> {
        Arc::clone(&self.drivers)
    }

    /// Enabled startup entries FixPoint can switch, with their keys. Remembers them.
    pub fn startup_entries(&self) -> Availability<Vec<(String, StartupItem)>> {
        let list = match self.platform.scan_probe().startup_items() {
            Availability::Value(l) => l,
            Availability::NotSupported { reason } => return Availability::NotSupported { reason },
            Availability::PermissionRequired => return Availability::PermissionRequired,
            Availability::Error(e) => return Availability::Error(e),
        };
        let out: Vec<(String, StartupItem)> = list
            .enabled
            .into_iter()
            .filter_map(|i| Some((startup_key(i.switch.as_ref()?), i)))
            .collect();
        if let Ok(mut seen) = self.startup.lock() {
            for (k, i) in &out {
                seen.insert(k.clone(), i.clone());
            }
        }
        Availability::Value(out)
    }

    fn startup_on(&self, key: &str) -> Availability<bool> {
        match self.startup_entries() {
            Availability::Value(list) => Availability::Value(list.iter().any(|(k, _)| k == key)),
            Availability::NotSupported { reason } => Availability::NotSupported { reason },
            Availability::PermissionRequired => Availability::PermissionRequired,
            Availability::Error(e) => Availability::Error(e),
        }
    }

    fn remembered(&self, key: &str) -> Option<StartupItem> {
        let _ = self.startup_entries();
        self.startup.lock().ok().and_then(|s| s.get(key).cloned())
    }

    fn system_drive() -> String {
        let d = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_ascii_uppercase();
        if d.len() == 2 && d.ends_with(':') {
            d
        } else {
            "C:".into()
        }
    }

    fn resolve_service(&self, name: &str) -> Result<Target, String> {
        let role = ServiceRole::from_windows_service(name).ok_or_else(|| format!("{name} isn't a service FixPoint knows"))?;
        let (service, display) = role.windows_service();
        match self.platform.device_probe().service(role).status {
            Availability::Value(None) => return Err(format!("{display} isn't installed on this PC.")),
            Availability::Value(Some(s)) if s.start == StartType::Disabled => {
                return Err(format!(
                    "{display} is disabled in Services. FixPoint won't change how a service starts; switch it back on in Services if you need it."
                ))
            }
            _ => {}
        }
        Ok(Target {
            subject: Subject { label: display.into(), elevated: true },
            action: HelperRequest::RestartService { name: service.into() },
            probe: Probe::Service(service.into()),
        })
    }

    fn resolve_device(&self, key: &str) -> Result<Target, String> {
        let list = self.platform.device_probe().devices()?;
        let raw = list
            .into_iter()
            .find(|d| fp_engine::devices::key(&d.instance_id) == key)
            .ok_or("That device isn't connected any more.")?;
        let dev = fp_engine::devices::device(&raw);
        if dev.problem_code != Some(22) {
            return Err(format!("{} isn't turned off in Windows, so there's nothing to turn on.", dev.name));
        }
        Ok(Target {
            subject: Subject { label: dev.name, elevated: true },
            action: HelperRequest::EnableDevice { instance: raw.instance_id },
            probe: Probe::Device(key.into()),
        })
    }

    fn resolve_startup(&self, key: &str, want_on: bool) -> Result<Target, String> {
        let item = self.remembered(key).ok_or("That startup entry wasn't found. Run a scan to refresh the list.")?;
        let sw = item.switch.ok_or("FixPoint can't switch this entry")?;
        if !want_on && startup_is_protected(&sw.value) {
            return Err(format!("{} is part of Windows security, so FixPoint leaves it on.", item.name));
        }
        Ok(Target {
            subject: Subject { label: item.name.trim().to_owned(), elevated: sw.machine },
            action: HelperRequest::SetStartup { sub: sw.sub.into(), value: sw.value, enabled: want_on, machine: sw.machine },
            probe: Probe::Startup { key: key.into(), want_on },
        })
    }

    fn read_service(&self, name: &str) -> Reading {
        let Some(role) = ServiceRole::from_windows_service(name) else {
            return Reading::unknown("Service", "Not a known service", "Service Control Manager");
        };
        let (_, display) = role.windows_service();
        let signal = format!("{display} service");
        let src = "Service Control Manager";
        match self.platform.device_probe().service(role).status {
            Availability::Value(Some(s)) => match s.state {
                RunState::Running => Reading::new(CheckState::Pass, &signal, "Running", src),
                RunState::Stopped => Reading::new(CheckState::Fail, &signal, "Stopped", src),
                RunState::Changing => Reading::new(CheckState::Fail, &signal, "Starting or stopping", src),
            },
            Availability::Value(None) => Reading::new(CheckState::Blocked, &signal, "Not installed", src),
            other => Reading::unknown(&signal, why(&other), src),
        }
    }

    fn read_device(&self, key: &str) -> Reading {
        let src = "Operating system device list";
        let list = match self.platform.device_probe().devices() {
            Ok(l) => l,
            Err(e) => return Reading::unknown("Device status", e, src),
        };
        let Some(raw) = list.iter().find(|d| fp_engine::devices::key(&d.instance_id) == key) else {
            return Reading::unknown("Device status", "The device wasn't found", src);
        };
        let d = fp_engine::devices::device(raw);
        let observed = match d.problem_code {
            Some(code) => format!("Problem code {code}: {}", d.explanation),
            None => d.explanation.clone(),
        };
        let state = match d.state {
            DeviceState::Disabled if d.problem_code == Some(22) => CheckState::Fail,
            DeviceState::Disabled
            | DeviceState::DriverMissing
            | DeviceState::DriverError { .. }
            | DeviceState::PossibleHardwareFault => CheckState::Blocked,
            _ => CheckState::Pass,
        };
        Reading::new(state, &format!("{} status", d.name), observed, src)
    }

    fn read_space(&self) -> Reading {
        let src = "File system";
        let vols = self.platform.scan_probe().volumes();
        let Some(v) = vols.value().and_then(|l| l.iter().find(|v| v.is_system).cloned()) else {
            let reason = if vols.is_available() { "The system drive wasn't found".into() } else { why(&vols) };
            return Reading::unknown("Free space", reason, src);
        };
        let low = !fp_engine::rules::space(&Availability::Value(vec![v.clone()]), &self.cfg).findings.is_empty();
        let s = &self.cfg.space;
        let percent = if v.total_bytes > 0.0 { v.available_bytes / v.total_bytes * 100.0 } else { 0.0 };
        let observed = format!("{} free of {} ({percent:.0}%)", gb(v.available_bytes), gb(v.total_bytes));
        Reading::new(if low { CheckState::Fail } else { CheckState::Pass }, "Free space on the system drive", observed, src)
            .with_threshold(format!("{:.0}% or {:.0} GB free", s.medium_free_percent, s.medium_free_gb))
            .with_amount(v.available_bytes)
    }

    fn read_connectivity() -> Reading {
        let src = "Windows network connectivity";
        let signal = "Internet access";
        match fp_platform::connectivity() {
            Availability::Value(c) => {
                let (state, text, level) = match c {
                    Connectivity::Internet => (CheckState::Pass, "Connected to the internet", 3.0),
                    Connectivity::Constrained => (CheckState::Fail, "Limited (a sign-in page or restricted network)", 2.0),
                    Connectivity::LocalOnly => (CheckState::Fail, "Local network only, no internet", 1.0),
                    Connectivity::None => (CheckState::Fail, "Not connected to any network", 0.0),
                };
                Reading::new(state, signal, text, src).with_amount(level)
            }
            other => Reading::unknown(signal, why(&other), src),
        }
    }
}

impl RepairHost for SystemHost {
    fn resolve(&self, kind: PlanKind, target: Option<&str>) -> Result<Target, String> {
        if !self.supported {
            return Err("Repairs run on Windows only in this version.".into());
        }
        let t = target.unwrap_or_default();
        match kind {
            PlanKind::RestartService => self.resolve_service(t),
            PlanKind::EnableDevice => self.resolve_device(t),
            PlanKind::DisableStartup => self.resolve_startup(t, false),
            PlanKind::EnableStartup => self.resolve_startup(t, true),
            PlanKind::NetworkQuickFix => Ok(Target {
                subject: Subject { label: "Network settings".into(), elevated: true },
                action: HelperRequest::NetworkQuickFix,
                probe: Probe::Connectivity,
            }),
            PlanKind::Cleanup => {
                let drive = Self::system_drive();
                Ok(Target {
                    subject: Subject { label: format!("Drive {drive}"), elevated: true },
                    action: HelperRequest::Cleanup { drive },
                    probe: Probe::FreeSpace,
                })
            }
            PlanKind::SystemFiles => Ok(Target {
                subject: Subject { label: "Windows system files".into(), elevated: true },
                action: HelperRequest::SystemFiles,
                probe: Probe::ComponentStore,
            }),
            PlanKind::UpdateDriver => self.resolve_update(t),
            PlanKind::RemoveDriver => self.resolve_remove(t),
        }
    }

    fn read(&self, probe: &Probe) -> Reading {
        match probe {
            Probe::Service(name) => self.read_service(name),
            Probe::Device(key) => self.read_device(key),
            Probe::Connectivity => Self::read_connectivity(),
            Probe::FreeSpace => self.read_space(),
            Probe::Startup { key, want_on } => {
                let src = "Startup apps (as Task Manager shows them)";
                match self.startup_on(key) {
                    Availability::Value(on) => {
                        let state = if on == *want_on { CheckState::Pass } else { CheckState::Fail };
                        Reading::new(state, "Startup entry", if on { "On" } else { "Off" }, src)
                    }
                    other => Reading::unknown("Startup entry", why(&other), src),
                }
            }
            Probe::ComponentStore => {
                Reading::unknown("Component store (DISM)", "Checked by the repair itself, with administrator permission", "DISM health check")
            }
            Probe::Driver { device_key, candidate_key, version } => self.read_driver(device_key, candidate_key, version),
            Probe::DriverGone { device_key, inf } => self.read_driver_gone(device_key, inf),
        }
    }

    fn startup_targets(&self) -> Result<Vec<(String, String)>, String> {
        if !self.supported {
            return Err("Repairs run on Windows only in this version.".into());
        }
        match self.startup_entries() {
            Availability::Value(list) => Ok(list
                .into_iter()
                .filter(|(_, i)| !i.switch.as_ref().is_some_and(|sw| startup_is_protected(&sw.value)))
                .map(|(k, i)| (k, i.name.trim().to_owned()))
                .collect()),
            other => Err(why(&other)),
        }
    }

    fn driver_targets(&self) -> Vec<(String, String)> {
        if self.supported {
            self.verified_drivers()
        } else {
            Vec::new()
        }
    }

    fn run(&self, action: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        match action {
            HelperRequest::InstallDriver { .. } => self.run_install(action, sink),
            _ => self.runner.run(action, elevate, sink),
        }
    }
}
