//! Engine thresholds and weights from `engine.toml`, compiled into the binary so a shipped
//! app can't be misconfigured. Unknown keys are rejected, so a typo fails the tests.

use serde::Deserialize;

const EMBEDDED: &str = include_str!("../engine.toml");

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineConfig {
    pub scoring: Scoring,
    pub window: Window,
    pub cpu: Cpu,
    pub memory: Memory,
    pub disk: Disk,
    pub space: Space,
    pub startup: Startup,
    pub power: Power,
    pub restart: Restart,
    pub devices: Devices,
    pub drives: Drives,
    pub thermal: Thermal,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scoring {
    pub evidence: f64,
    pub persistence: f64,
    pub user_impact: f64,
    pub unavailable_penalty: f64,
    pub critical_confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub seconds: u32,
    pub sustained_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cpu {
    pub threshold_percent: f64,
    pub high_percent: f64,
    pub min_window_s: u32,
    pub user_impact: f64,
    pub w_sustained: f64,
    pub w_processes: f64,
    pub w_peak: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    pub threshold_percent: f64,
    pub high_percent: f64,
    pub min_window_s: u32,
    pub low_available_gb: f64,
    pub user_impact: f64,
    pub w_sustained: f64,
    pub w_low_available: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disk {
    pub busy_percent: f64,
    pub min_window_s: u32,
    pub user_impact: f64,
    pub w_sustained: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    pub medium_free_percent: f64,
    pub medium_free_gb: f64,
    pub high_free_percent: f64,
    pub high_free_gb: f64,
    pub critical_free_gb: f64,
    pub min_volume_gb: f64,
    pub user_impact: f64,
    pub w_reading: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Startup {
    pub low_count: usize,
    pub medium_count: usize,
    pub user_impact: f64,
    pub w_count: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Power {
    pub user_impact: f64,
    pub w_saver: f64,
    pub w_mode: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restart {
    pub user_impact: f64,
    pub w_strong: f64,
    pub w_weak: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Devices {
    pub user_impact: f64,
    pub w_problem_code: f64,
    pub w_graph: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drives {
    pub user_impact: f64,
    pub w_self_report: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thermal {
    pub cpu_hot_c: f64,
    pub gpu_hot_c: f64,
    pub drive_hot_c: f64,
    pub battery_hot_c: f64,
    pub board_hot_c: f64,
    pub critical_margin_c: f64,
    pub idle_cpu_percent: f64,
    pub min_samples: usize,
    pub read_every_ticks: u32,
    pub user_impact: f64,
    pub w_sustained: f64,
    pub w_idle: f64,
}

impl EngineConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    /// The configuration shipped in the binary. Its validity is checked by a unit test.
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("engine.toml is checked by tests")
    }

    fn validate(&self) -> Result<(), String> {
        let s = &self.scoring;
        if ((s.evidence + s.persistence + s.user_impact) - 1.0).abs() > 1e-6 {
            return Err("scoring weights must sum to 1".into());
        }
        let unit = [
            ("scoring.unavailable_penalty", s.unavailable_penalty),
            ("scoring.critical_confidence", s.critical_confidence),
            ("window.sustained_ratio", self.window.sustained_ratio),
            ("cpu.w_sustained", self.cpu.w_sustained),
            ("cpu.w_processes", self.cpu.w_processes),
            ("cpu.w_peak", self.cpu.w_peak),
            ("memory.w_sustained", self.memory.w_sustained),
            ("memory.w_low_available", self.memory.w_low_available),
            ("disk.w_sustained", self.disk.w_sustained),
            ("power.w_saver", self.power.w_saver),
            ("power.w_mode", self.power.w_mode),
            ("restart.w_strong", self.restart.w_strong),
            ("restart.w_weak", self.restart.w_weak),
            ("startup.w_count", self.startup.w_count),
            ("space.w_reading", self.space.w_reading),
            ("devices.w_problem_code", self.devices.w_problem_code),
            ("devices.w_graph", self.devices.w_graph),
            ("devices.user_impact", self.devices.user_impact),
            ("drives.user_impact", self.drives.user_impact),
            ("drives.w_self_report", self.drives.w_self_report),
            ("thermal.user_impact", self.thermal.user_impact),
            ("thermal.w_sustained", self.thermal.w_sustained),
            ("thermal.w_idle", self.thermal.w_idle),
        ];
        if let Some((name, _)) = unit.iter().find(|(_, v)| !(0.0..=1.0).contains(v)) {
            return Err(format!("{name} must be between 0 and 1"));
        }
        if self.cpu.min_window_s > self.window.seconds || self.memory.min_window_s > self.window.seconds {
            return Err("a rule's minimum window can't exceed window.seconds".into());
        }
        if self.thermal.min_samples == 0 || self.thermal.read_every_ticks == 0 {
            return Err("thermal.min_samples and thermal.read_every_ticks must be at least 1".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_config_is_valid() {
        let c = EngineConfig::embedded();
        assert_eq!(c.window.seconds, 60);
        assert!((c.window.sustained_ratio - 0.6).abs() < 1e-9);
    }

    #[test]
    fn rejects_bad_weights_and_typos() {
        let bad_sum = EMBEDDED.replace("evidence = 0.35", "evidence = 0.5");
        assert!(EngineConfig::parse(&bad_sum).is_err());
        let typo = EMBEDDED.replace("w_peak = 0.2", "w_peek = 0.2");
        assert!(EngineConfig::parse(&typo).is_err());
        let out_of_range = EMBEDDED.replace("w_weak = 0.3", "w_weak = 1.3");
        assert!(EngineConfig::parse(&out_of_range).is_err());
    }
}
