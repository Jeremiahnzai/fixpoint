//! Platform adapters (spec §3, §4).
//!
//! Every OS-specific reading sits behind [`Platform`] and [`MetricsSampler`], so
//! `fp-engine` can be tested headless against [`mock`]. Every reading is an
//! `Availability<T>`: an adapter says why a value is missing instead of returning 0 (H8).

mod common;
pub mod mock;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(windows, target_os = "linux")))]
mod other;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

use fp_model::{DeviceInfo, MetricsSample, Os};

/// Identity of the machine the app is running on.
pub trait SystemIdentity: Send + Sync {
    fn os(&self) -> Os;
    fn arch(&self) -> &str;
}

/// The adapter for the OS this binary was compiled for.
#[derive(Debug, Default, Clone, Copy)]
pub struct Native;

impl SystemIdentity for Native {
    fn os(&self) -> Os {
        Os::current()
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }
}

/// Read-only access to one machine.
pub trait Platform: Send + Sync {
    /// Mostly static facts. May be slow (WMI, sysfs); call it from a blocking thread.
    fn device_info(&self) -> DeviceInfo;
    /// A fresh sampler for live readings. Cheap: no OS queries until [`MetricsSampler::prime`].
    fn sampler(&self) -> Box<dyn MetricsSampler>;
}

/// Produces live samples. Rates (CPU, network) are computed between consecutive calls.
pub trait MetricsSampler: Send {
    /// Take a baseline without producing a sample. Call before the first `sample()` and
    /// after any pause, so the first value isn't an average over the pause.
    fn prime(&mut self);
    fn sample(&mut self) -> MetricsSample;
}

/// The platform adapter for the current OS.
pub fn native() -> Arc<dyn Platform> {
    #[cfg(windows)]
    let platform = windows::WindowsPlatform;
    #[cfg(target_os = "linux")]
    let platform = linux::LinuxPlatform;
    #[cfg(not(any(windows, target_os = "linux")))]
    let platform = other::OtherPlatform;
    Arc::new(platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_matches_compile_target() {
        assert_eq!(Native.arch(), std::env::consts::ARCH);
        assert_eq!(Native.os(), Os::current());
    }
}
