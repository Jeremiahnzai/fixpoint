//! Deterministic adapters for headless tests. Never used to present data as real.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use fp_model::{
    Availability, DeviceInfo, EndOutcome, EndPolicy, MemoryReading, MetricsSample, Os, ProcessInfo,
    ProcessKind, TrackingSupport,
};

pub use crate::mock_devices::{raw_device, MockDevices, RUNNING};
use crate::mock_devices::MockDeviceProbe;
use crate::{
    DeviceProbe, DriveHealth, DriveState, Fan, ForegroundProbe, MetricsSampler, Platform, PowerState, ProcessLister,
    RestartSignal, ScanProbe, SensorKind, StartupList, SystemIdentity, Temperature, VolumeInfo,
};

#[derive(Debug, Clone)]
pub struct MockSystem {
    pub os: Os,
    pub arch: String,
}

impl SystemIdentity for MockSystem {
    fn os(&self) -> Os {
        self.os
    }

    fn arch(&self) -> &str {
        &self.arch
    }
}

/// A platform that replays a scripted CPU series, cycling when it runs out.
#[derive(Clone)]
pub struct MockPlatform {
    pub info: DeviceInfo,
    pub cpu_series: Vec<f64>,
    /// Number of `sample()` calls across all samplers; lets tests prove "no work when idle".
    pub samples_taken: Arc<AtomicUsize>,
    /// Successive process lists, cycled.
    pub process_frames: Vec<Vec<ProcessInfo>>,
    /// Successive foreground executables, cycled.
    pub foreground: Vec<Option<String>>,
    /// What scan probes report.
    pub scan: MockScan,
    /// What device probes report.
    pub devices: MockDevices,
}

/// Scripted scan readings. The defaults describe a healthy machine.
#[derive(Clone)]
pub struct MockScan {
    /// Disk active time, cycled; empty means "not supported".
    pub disk_busy: Vec<f64>,
    pub volumes: Availability<Vec<VolumeInfo>>,
    pub startup: Availability<StartupList>,
    pub power: PowerState,
    pub restart: Vec<RestartSignal>,
    pub uptime_s: Availability<u64>,
    pub drives: Availability<Vec<DriveHealth>>,
    /// Successive temperature readings, cycled; empty means "not supported".
    pub temperatures: Vec<Availability<Vec<Temperature>>>,
    pub fans: Availability<Vec<Fan>>,
}

/// One mock temperature sensor.
pub fn temperature(label: &str, kind: SensorKind, celsius: f64, critical_c: Option<f64>) -> Temperature {
    Temperature { label: label.into(), kind, celsius, critical_c, source: "mock" }
}

/// A scripted firmware source.
pub struct MockFirmware {
    pub available: Result<(), String>,
    pub updates: Result<Vec<fp_model::FirmwareUpdate>, String>,
}

impl crate::FirmwareSource for MockFirmware {
    fn available(&self) -> Result<(), String> {
        self.available.clone()
    }

    fn updates(&self) -> Result<Vec<fp_model::FirmwareUpdate>, String> {
        self.updates.clone()
    }
}

/// One mock drive.
pub fn drive(name: &str, state: DriveState) -> DriveHealth {
    DriveHealth { name: name.into(), state, detail: format!("mock: {state:?}"), wear_percent: None, source: "mock" }
}

impl Default for MockScan {
    fn default() -> Self {
        Self {
            disk_busy: vec![5.0],
            volumes: Availability::Value(vec![VolumeInfo {
                mount: "C:\\".into(),
                total_bytes: 500e9,
                available_bytes: 200e9,
                is_system: true,
            }]),
            startup: Availability::Value(StartupList { enabled: Vec::new(), disabled: 0, source: "mock".into() }),
            power: PowerState {
                mode: Availability::not_supported("mock"),
                saver_on: Availability::Value(false),
                on_ac: Availability::Value(true),
            },
            restart: vec![RestartSignal {
                name: "Mock flag",
                source: "mock",
                strong: true,
                present: Availability::Value(false),
            }],
            uptime_s: Availability::Value(3600),
            drives: Availability::Value(vec![drive("Mock SSD", DriveState::Healthy)]),
            temperatures: vec![Availability::Value(vec![temperature("Mock CPU", SensorKind::Cpu, 55.0, None)])],
            fans: Availability::not_supported("mock: no fans"),
        }
    }
}

struct MockScanProbe {
    script: MockScan,
    next: usize,
    next_temp: usize,
}

impl ScanProbe for MockScanProbe {
    fn prime(&mut self) {}

    fn disk_busy_percent(&mut self) -> Availability<f64> {
        if self.script.disk_busy.is_empty() {
            return Availability::not_supported("mock: no disk series");
        }
        let v = self.script.disk_busy[self.next % self.script.disk_busy.len()];
        self.next += 1;
        Availability::Value(v)
    }

    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>> {
        self.script.volumes.clone()
    }

    fn startup_items(&mut self) -> Availability<StartupList> {
        self.script.startup.clone()
    }

    fn power(&mut self) -> PowerState {
        self.script.power.clone()
    }

    fn restart_signals(&mut self) -> Vec<RestartSignal> {
        self.script.restart.clone()
    }

    fn uptime_s(&mut self) -> Availability<u64> {
        self.script.uptime_s.clone()
    }

    fn drive_health(&mut self) -> Availability<Vec<DriveHealth>> {
        self.script.drives.clone()
    }

    fn temperatures(&mut self) -> Availability<Vec<Temperature>> {
        let list = &self.script.temperatures;
        if list.is_empty() {
            return Availability::not_supported("mock: no sensors");
        }
        let v = list[self.next_temp % list.len()].clone();
        self.next_temp += 1;
        v
    }

    fn fans(&mut self) -> Availability<Vec<Fan>> {
        self.script.fans.clone()
    }
}

impl MockPlatform {
    pub fn new(cpu_series: Vec<f64>) -> Self {
        Self {
            info: DeviceInfo::all_error("mock"),
            cpu_series,
            samples_taken: Arc::new(AtomicUsize::new(0)),
            process_frames: Vec::new(),
            foreground: Vec::new(),
            scan: MockScan::default(),
            devices: MockDevices::default(),
        }
    }
}

impl Platform for MockPlatform {
    fn device_info(&self) -> DeviceInfo {
        self.info.clone()
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        Box::new(MockSampler {
            series: self.cpu_series.clone(),
            next: 0,
            primed: 0,
            counter: Arc::clone(&self.samples_taken),
        })
    }

    fn process_lister(&self) -> Box<dyn ProcessLister> {
        Box::new(MockLister::new(self.process_frames.clone()))
    }

    fn foreground_probe(&self) -> Box<dyn ForegroundProbe> {
        Box::new(MockProbe::new(self.foreground.clone()))
    }

    fn end_process(&self, _pid: u32, _started_unix_s: Option<u32>) -> EndOutcome {
        EndOutcome::Refused { reason: "mock".into() }
    }

    fn app_icon(&self, _exe_path: &str) -> Option<String> {
        None
    }

    fn scan_probe(&self) -> Box<dyn ScanProbe> {
        Box::new(MockScanProbe { script: self.scan.clone(), next: 0, next_temp: 0 })
    }

    fn device_probe(&self) -> Box<dyn DeviceProbe> {
        Box::new(MockDeviceProbe(self.devices.clone()))
    }
}

/// A process row for tests.
pub fn process(pid: u32, name: &str, cpu_tenths: u32) -> ProcessInfo {
    ProcessInfo {
        pid,
        name: name.into(),
        description: None,
        exe_path: None,
        kind: ProcessKind::Background,
        cpu_tenths,
        memory_tenth_mib: 100,
        started_unix_s: Some(1_700_000_000),
        publisher: Availability::not_supported("mock"),
        end: EndPolicy::Allowed,
    }
}

/// Replays process lists; an empty script fails like an unreadable process table.
pub struct MockLister {
    frames: Vec<Vec<ProcessInfo>>,
    next: usize,
}

impl MockLister {
    pub fn new(frames: Vec<Vec<ProcessInfo>>) -> Self {
        Self { frames, next: 0 }
    }
}

impl ProcessLister for MockLister {
    fn prime(&mut self) {}

    fn list(&mut self) -> Result<Vec<ProcessInfo>, String> {
        if self.frames.is_empty() {
            return Err("mock: no process frames".into());
        }
        let frame = self.frames[self.next % self.frames.len()].clone();
        self.next += 1;
        Ok(frame)
    }
}

/// Replays foreground executables.
pub struct MockProbe {
    names: Vec<Option<String>>,
    next: usize,
}

impl MockProbe {
    pub fn new(names: Vec<Option<String>>) -> Self {
        Self { names, next: 0 }
    }
}

impl ForegroundProbe for MockProbe {
    fn support(&self) -> TrackingSupport {
        TrackingSupport::Supported
    }

    fn foreground_exe(&mut self) -> Option<String> {
        if self.names.is_empty() {
            return None;
        }
        let name = self.names[self.next % self.names.len()].clone();
        self.next += 1;
        name
    }
}

pub struct MockSampler {
    series: Vec<f64>,
    next: usize,
    pub primed: usize,
    counter: Arc<AtomicUsize>,
}

impl MetricsSampler for MockSampler {
    fn prime(&mut self) {
        self.primed += 1;
    }

    fn sample(&mut self) -> MetricsSample {
        let n = self.counter.fetch_add(1, Ordering::SeqCst);
        let cpu = if self.series.is_empty() {
            Availability::not_supported("mock: no series")
        } else {
            let v = self.series[self.next % self.series.len()];
            self.next += 1;
            Availability::Value(v)
        };
        MetricsSample {
            t_ms: n as f64 * 1000.0,
            cpu_percent: cpu,
            memory: Availability::Value(MemoryReading {
                used_bytes: 4e9,
                total_bytes: 16e9,
                available_bytes: 12e9,
            }),
            storage: Availability::not_supported("mock"),
            battery: Availability::not_supported("mock"),
            network: Availability::not_supported("mock"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_series_and_counts() {
        let p = MockPlatform::new(vec![10.0, 20.0]);
        let mut s = p.sampler();
        let vals: Vec<_> = (0..3).map(|_| s.sample().cpu_percent).collect();
        assert_eq!(
            vals,
            vec![Availability::Value(10.0), Availability::Value(20.0), Availability::Value(10.0)]
        );
        assert_eq!(p.samples_taken.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn mock_system_returns_what_it_was_given() {
        let m = MockSystem { os: Os::Linux, arch: "aarch64".into() };
        assert_eq!(m.os(), Os::Linux);
        assert_eq!(m.arch(), "aarch64");
    }
}
