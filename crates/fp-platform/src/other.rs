//! Fallback for operating systems without a dedicated adapter yet (macOS until M8).
//! Live CPU/memory/disk/network come from sysinfo; everything else says it isn't implemented.

use fp_model::{Availability, BatteryReading, DeviceInfo};
use sysinfo::System;

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::{MetricsSampler, Platform};

pub(crate) struct OtherPlatform;

const NOT_YET: &str = "Not implemented for this operating system yet";

fn battery_now() -> Availability<BatteryReading> {
    Availability::not_supported(NOT_YET)
}

impl Platform for OtherPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: Availability::not_supported(NOT_YET),
            model: Availability::not_supported(NOT_YET),
            os_name: System::long_os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            os_version: System::os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health: Availability::not_supported(NOT_YET),
            network_adapters: Availability::not_supported(NOT_YET),
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        Box::new(SysinfoSampler::new("/", None, battery_now, None, NetFilter::Names(None)))
    }
}
