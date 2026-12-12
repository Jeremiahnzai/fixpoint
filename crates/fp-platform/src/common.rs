//! Live readings shared by every OS adapter, via `sysinfo`. OS-specific pieces (CPU
//! counter, battery, which network interfaces count) are plugged in by each adapter.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use fp_model::{
    Availability, BatteryReading, MemoryReading, MetricsSample, NetworkThroughput, StorageReading,
};
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, InterfaceOperationalState, MemoryRefreshKind,
    Networks, RefreshKind, System,
};

use crate::MetricsSampler;

/// An OS-native CPU utilisation source, preferred over sysinfo when it works.
pub(crate) trait CpuSource: Send {
    fn prime(&mut self);
    /// `None` if the reading failed; the caller then falls back to sysinfo.
    fn read(&mut self) -> Option<f64>;
}

/// Result of one network counter read.
pub(crate) enum NetDelta {
    /// Bytes (received, transmitted) since the previous read.
    Bytes(u64, u64),
    /// First read: nothing to compare against yet.
    Baseline,
    /// The source couldn't read anything; the caller falls back to sysinfo.
    Failed,
}

/// An OS-native network byte counter, preferred over sysinfo when it works.
pub(crate) trait NetSource: Send {
    fn deltas(&mut self) -> NetDelta;
}

/// Which network interfaces to sum for throughput (sysinfo path).
pub(crate) enum NetFilter {
    /// Resolved lazily on the sampler thread (may query WMI or sysfs).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Lazy(fn() -> Option<Vec<String>>),
    /// `None`: every interface that is up and not loopback.
    Names(Option<Vec<String>>),
}

pub(crate) struct SysinfoSampler {
    sys: Option<System>,
    disks: Option<Disks>,
    system_mount: String,
    cpu_source: Option<Box<dyn CpuSource>>,
    battery: fn() -> Availability<BatteryReading>,
    net_native: Option<Box<dyn NetSource>>,
    net_fallback: SysinfoNet,
    last_net: Option<Instant>,
}

/// Network deltas from sysinfo. Created on first use, so it costs nothing while a native
/// source works (on Windows its refresh walks every interface and re-reads all addresses).
pub(crate) struct SysinfoNet {
    networks: Option<Networks>,
    filter: NetFilter,
}

impl SysinfoNet {
    fn deltas(&mut self) -> NetDelta {
        if let NetFilter::Lazy(resolve) = self.filter {
            self.filter = NetFilter::Names(resolve());
        }
        let Some(networks) = self.networks.as_mut() else {
            self.networks = Networks::new_with_refreshed_list().ok();
            return if self.networks.is_some() { NetDelta::Baseline } else { NetDelta::Failed };
        };
        networks.refresh(true);
        let names = match &self.filter {
            NetFilter::Names(n) => n.as_deref(),
            NetFilter::Lazy(_) => None,
        };
        let (mut rx, mut tx) = (0u64, 0u64);
        for (name, data) in networks.iter() {
            let name = name.to_string_lossy();
            let included = match names {
                Some(list) => list.iter().any(|n| *n == name),
                None => {
                    data.operational_state() == InterfaceOperationalState::Up
                        && !is_loopback(&name)
                }
            };
            if included {
                rx = rx.saturating_add(data.received());
                tx = tx.saturating_add(data.transmitted());
            }
        }
        NetDelta::Bytes(rx, tx)
    }
}

impl SysinfoSampler {
    pub(crate) fn new(
        system_mount: impl Into<String>,
        cpu_source: Option<Box<dyn CpuSource>>,
        battery: fn() -> Availability<BatteryReading>,
        net_native: Option<Box<dyn NetSource>>,
        net_filter: NetFilter,
    ) -> Self {
        Self {
            sys: None,
            disks: None,
            system_mount: system_mount.into(),
            cpu_source,
            battery,
            net_native,
            net_fallback: SysinfoNet { networks: None, filter: net_filter },
            last_net: None,
        }
    }

    fn net_deltas(&mut self) -> NetDelta {
        match self.net_native.as_mut().map(|s| s.deltas()) {
            Some(NetDelta::Failed) | None => self.net_fallback.deltas(),
            Some(d) => d,
        }
    }

    fn cpu(&mut self) -> Availability<f64> {
        // sysinfo is refreshed only when the native counter fails, not on every tick.
        let native = self.cpu_source.as_mut().and_then(|s| s.read());
        let value = native.or_else(|| {
            self.sys.as_mut().map(|sys| {
                sys.refresh_cpu_usage();
                f64::from(sys.global_cpu_usage())
            })
        });
        match value {
            Some(v) if v.is_finite() => Availability::Value(v.clamp(0.0, 100.0)),
            _ => Availability::Error("CPU usage couldn't be read".into()),
        }
    }

    fn memory(&mut self) -> Availability<MemoryReading> {
        let Some(sys) = self.sys.as_mut() else {
            return Availability::Error("System information couldn't be initialised".into());
        };
        sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let total = sys.total_memory();
        if total == 0 {
            return Availability::Error("Memory size couldn't be read".into());
        }
        Availability::Value(MemoryReading {
            used_bytes: sys.used_memory() as f64,
            total_bytes: total as f64,
            available_bytes: sys.available_memory() as f64,
        })
    }

    fn storage(&mut self) -> Availability<StorageReading> {
        let Some(disks) = self.disks.as_mut() else {
            return Availability::Error("Drive information couldn't be initialised".into());
        };
        disks.refresh_specifics(false, DiskRefreshKind::nothing().with_storage());
        let want = self.system_mount.to_lowercase();
        let found = disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().to_lowercase() == want);
        match found {
            Some(d) if d.total_space() > 0 => Availability::Value(StorageReading {
                mount: d.mount_point().to_string_lossy().into_owned(),
                total_bytes: d.total_space() as f64,
                available_bytes: d.available_space() as f64,
            }),
            Some(_) => Availability::Error("The system drive reported no size".into()),
            None => Availability::Error(format!("System drive {} not found", self.system_mount)),
        }
    }

    fn network(&mut self) -> Availability<NetworkThroughput> {
        let deltas = self.net_deltas();
        let now = Instant::now();
        let elapsed = self
            .last_net
            .replace(now)
            .map(|t| now.duration_since(t).as_secs_f64());
        match (deltas, elapsed) {
            (NetDelta::Bytes(rx, tx), Some(secs)) if secs > 0.05 => Availability::Value(NetworkThroughput {
                rx_bytes_per_s: rx as f64 / secs,
                tx_bytes_per_s: tx as f64 / secs,
            }),
            (NetDelta::Failed, _) => Availability::Error("Network counters couldn't be read".into()),
            _ => Availability::Error("Waiting for a second reading".into()),
        }
    }
}

fn is_loopback(name: &str) -> bool {
    name == "lo" || name.to_lowercase().contains("loopback")
}

/// Today's date in UTC, for systems without a local-time adapter.
#[allow(dead_code)] // unused on Windows, which has GetLocalTime
pub(crate) fn utc_today() -> fp_model::LocalDate {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    fp_model::LocalDate::from_days((secs / 86_400) as i64)
}

pub(crate) fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

impl MetricsSampler for SysinfoSampler {
    fn prime(&mut self) {
        if self.sys.is_none() {
            self.sys = System::new_with_specifics(
                RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_usage()),
            )
            .ok();
        }
        if self.disks.is_none() {
            self.disks =
                Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
                    .ok();
        }
        if let Some(sys) = self.sys.as_mut() {
            sys.refresh_cpu_usage();
        }
        let _baseline = self.net_deltas();
        self.last_net = Some(Instant::now());
        if let Some(src) = self.cpu_source.as_mut() {
            src.prime();
        }
    }

    fn sample(&mut self) -> MetricsSample {
        MetricsSample {
            t_ms: now_ms(),
            cpu_percent: self.cpu(),
            memory: self.memory(),
            storage: self.storage(),
            battery: (self.battery)(),
            network: self.network(),
        }
    }
}

/// Values that firmware vendors leave in place of a real manufacturer or model.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn is_placeholder(s: &str) -> bool {
    let t = s.trim().to_lowercase();
    t.is_empty()
        || [
            "to be filled by o.e.m.",
            "system manufacturer",
            "system product name",
            "default string",
            "not applicable",
            "o.e.m.",
            "none",
        ]
        .contains(&t.as_str())
}

/// Wrap a firmware string, rejecting placeholders.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn firmware_string(raw: Option<String>) -> Availability<String> {
    match raw {
        Some(s) if !is_placeholder(&s) => Availability::Value(s.trim().to_owned()),
        Some(_) => Availability::not_supported("The manufacturer didn't record this in the firmware"),
        None => Availability::not_supported("Not reported by the firmware"),
    }
}

/// CPU name and core counts via sysinfo.
pub(crate) fn cpu_facts() -> (Availability<String>, Availability<u32>, Availability<u32>) {
    let sys = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing()));
    let (name, logical) = match &sys {
        Ok(s) => {
            let name = s
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_owned())
                .filter(|b| !b.is_empty());
            let n = u32::try_from(s.cpus().len()).unwrap_or(u32::MAX);
            (
                name.map_or_else(|| Availability::not_supported("CPU name not reported"), Availability::Value),
                if n == 0 {
                    Availability::Error("No processors reported".into())
                } else {
                    Availability::Value(n)
                },
            )
        }
        Err(e) => (Availability::Error(e.to_string()), Availability::Error(e.to_string())),
    };
    let physical = match System::physical_core_count() {
        Ok(n) if n > 0 => Availability::Value(u32::try_from(n).unwrap_or(u32::MAX)),
        Ok(_) => Availability::not_supported("Physical core count not reported"),
        Err(e) => Availability::Error(e.to_string()),
    };
    (name, logical, physical)
}

pub(crate) fn host_name() -> Availability<String> {
    match System::host_name() {
        Ok(h) if !h.trim().is_empty() => Availability::Value(h),
        Ok(_) => Availability::not_supported("No computer name set"),
        Err(e) => Availability::Error(e.to_string()),
    }
}

pub(crate) fn memory_total() -> Availability<f64> {
    match System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    ) {
        Ok(s) if s.total_memory() > 0 => Availability::Value(s.total_memory() as f64),
        Ok(_) => Availability::Error("Memory size couldn't be read".into()),
        Err(e) => Availability::Error(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_rejected() {
        for p in ["To be filled by O.E.M.", " System Product Name ", "Default string", ""] {
            assert!(is_placeholder(p), "{p:?}");
        }
        assert!(!is_placeholder("ThinkPad X1 Carbon"));
        assert!(!firmware_string(Some("System manufacturer".into())).is_available());
        assert_eq!(
            firmware_string(Some(" LENOVO ".into())),
            Availability::Value("LENOVO".into())
        );
    }

    #[test]
    fn loopback_detection() {
        assert!(is_loopback("lo"));
        assert!(is_loopback("Loopback Pseudo-Interface 1"));
        assert!(!is_loopback("Wi-Fi"));
    }

    fn no_battery() -> Availability<BatteryReading> {
        Availability::not_supported("test")
    }

    /// Smoke test against the real OS: values are either readings or honest errors, never panics.
    #[test]
    fn samples_the_host_without_panicking() {
        let mut s = SysinfoSampler::new(
            if cfg!(windows) { "C:\\" } else { "/" },
            None,
            no_battery,
            None,
            NetFilter::Names(None),
        );
        s.prime();
        std::thread::sleep(std::time::Duration::from_millis(250));
        let sample = s.sample();
        if let Availability::Value(cpu) = sample.cpu_percent {
            assert!((0.0..=100.0).contains(&cpu));
        }
        if let Availability::Value(m) = &sample.memory {
            assert!(m.total_bytes > 0.0 && m.used_bytes <= m.total_bytes);
        }
        assert!(sample.network.is_available(), "{:?}", sample.network);
    }
}
