//! Windows adapter: sysinfo for memory and disk, the "% Processor Utility" counter for
//! CPU (what Task Manager shows), `GetIfEntry2` on hardware adapters for network,
//! `GetSystemPowerStatus` for live battery state and WMI for static facts (model, OS
//! edition, battery capacity, network adapters).

mod net;
mod pdh;
mod power;
mod wmi_info;

use fp_model::{Availability, DeviceInfo};

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::{MetricsSampler, Platform};

pub(crate) struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        let wmi = wmi_info::gather();
        let battery_health = if power::has_battery() {
            wmi.battery_health
        } else {
            Availability::not_supported("No battery detected")
        };
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: wmi.manufacturer,
            model: wmi.model,
            os_name: wmi.os_name,
            os_version: wmi.os_version,
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health,
            network_adapters: wmi.network_adapters,
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        Box::new(SysinfoSampler::new(
            format!("{drive}\\"),
            Some(Box::new(pdh::ProcessorUtility::default())),
            power::battery_now,
            Some(Box::new(net::HardwareCounters::default())),
            NetFilter::Lazy(wmi_info::hardware_adapter_names),
        ))
    }
}
