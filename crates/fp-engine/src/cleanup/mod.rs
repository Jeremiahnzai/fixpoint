//! Cleanup & Unused Apps (engine side): which apps are protected, an honest "last used" built
//! from the sources that know, junk-category wording and leftover folders. Rules and
//! thresholds come from `cleanup.toml`, compiled into the binary and checked by tests.

mod fuse;
mod junk;
mod leftovers;
mod protect;
#[cfg(test)]
mod protect_tests;

pub use fuse::{build_inventory, unused_apps, ScreenTimeSeen};
pub use junk::junk_report;
pub use leftovers::{find_leftovers, LeftoverQuery};
pub use protect::protection;

use fp_model::ProtectKind;
use serde::Deserialize;

const EMBEDDED: &str = include_str!("../../cleanup.toml");

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanupConfig {
    pub unused: Unused,
    pub protect: Vec<ProtectRule>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unused {
    /// Day thresholds the "Unused apps" tab offers.
    pub choices: Vec<u32>,
    pub default_days: u32,
    pub finding_days: u32,
    pub finding_min_gb: f64,
    pub w_history: f64,
    pub user_impact: f64,
}

/// One protected-app rule; see the comment at the top of `cleanup.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectRule {
    pub kind: ProtectKind,
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub publishers: Vec<String>,
    #[serde(default)]
    pub families: Vec<String>,
    pub reason: String,
}

impl CleanupConfig {
    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    /// The rules shipped in the binary. Their validity is checked by a unit test.
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).expect("cleanup.toml is checked by tests")
    }

    fn validate(&self) -> Result<(), String> {
        let u = &self.unused;
        if u.choices.is_empty() || !u.choices.contains(&u.default_days) {
            return Err("unused.default_days must be one of unused.choices".into());
        }
        if u.choices.iter().chain([&u.finding_days]).any(|d| *d == 0 || *d > 3650) {
            return Err("unused day thresholds must be between 1 and 3650".into());
        }
        if !(u.finding_min_gb > 0.0 && u.finding_min_gb.is_finite()) {
            return Err("unused.finding_min_gb must be above 0".into());
        }
        if !(0.0..=1.0).contains(&u.w_history) || !(0.0..=1.0).contains(&u.user_impact) {
            return Err("unused.w_history and unused.user_impact must be between 0 and 1".into());
        }
        if self.protect.is_empty() {
            return Err("at least one [[protect]] rule is required".into());
        }
        for (i, r) in self.protect.iter().enumerate() {
            if r.names.is_empty() && r.publishers.is_empty() && r.families.is_empty() {
                return Err(format!("protect rule {} matches nothing", i + 1));
            }
            if r.reason.trim().is_empty() {
                return Err(format!("protect rule {} needs a reason", i + 1));
            }
            let mut words = r.names.iter().chain(&r.publishers).chain(&r.families);
            if let Some(w) = words.find(|w| w.trim().len() < 3 || w.trim() != w.as_str() || w.to_lowercase() != **w) {
                return Err(format!("protect rule {}: \"{w}\" must be lowercase, trimmed and at least 3 characters", i + 1));
            }
        }
        Ok(())
    }
}
