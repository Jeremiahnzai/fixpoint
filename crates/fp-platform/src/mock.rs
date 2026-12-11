//! Deterministic adapters for headless tests. Never used to present data as real.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use fp_model::{
    Availability, DeviceInfo, EndOutcome, EndPolicy, MemoryReading, MetricsSample, Os, ProcessInfo,
    ProcessKind, TrackingSupport,
};

use crate::{ForegroundProbe, MetricsSampler, Platform, ProcessLister, SystemIdentity};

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
}

impl MockPlatform {
    pub fn new(cpu_series: Vec<f64>) -> Self {
        Self {
            info: DeviceInfo::all_error("mock"),
            cpu_series,
            samples_taken: Arc::new(AtomicUsize::new(0)),
            process_frames: Vec::new(),
            foreground: Vec::new(),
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
