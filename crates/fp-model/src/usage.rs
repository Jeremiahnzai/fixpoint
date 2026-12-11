//! Opt-in screen time (H9): executable names and seconds, nothing else.
//!
//! There is deliberately no field that could hold a window title, URL or document name.

use std::fmt;

use serde::{Deserialize, Serialize};
use specta::Type;

/// Retention choices offered in Settings (spec §7.5).
pub const RETENTION_CHOICES: [u32; 3] = [7, 14, 30];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageConfig {
    /// Off by default. Nothing is recorded unless the user turns this on.
    pub enabled: bool,
    /// Keep a small daily summary file on this device. Off: memory only, gone on exit.
    pub persist: bool,
    /// Days of summaries to keep: 7, 14 or 30.
    pub retention_days: u32,
}

impl Default for UsageConfig {
    fn default() -> Self {
        Self { enabled: false, persist: false, retention_days: 7 }
    }
}

impl UsageConfig {
    /// Snap retention to the nearest allowed choice.
    pub fn normalized(mut self) -> Self {
        self.retention_days = RETENTION_CHOICES
            .into_iter()
            .min_by_key(|c| c.abs_diff(self.retention_days))
            .unwrap_or(7);
        self
    }
}

/// Foreground time for one executable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppUsage {
    pub exe: String,
    pub seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum UsageRange {
    Today,
    /// The last 7 days, today included.
    Week,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageSummary {
    pub range: UsageRange,
    /// Most used first.
    pub apps: Vec<AppUsage>,
    pub total_seconds: u32,
    /// Days in the range that have any data.
    pub days_with_data: u32,
}

/// Whether foreground tracking can work in this session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TrackingSupport {
    Supported,
    Unsupported { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageStatus {
    pub support: TrackingSupport,
    pub config: UsageConfig,
    /// True while foreground time is actually being recorded.
    pub active: bool,
}

/// A calendar date in the user's time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl LocalDate {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01 (proleptic Gregorian; H. Hinnant's algorithm).
    pub fn to_days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    pub fn add_days(self, n: i64) -> Self {
        Self::from_days(self.to_days() + n)
    }

    /// Parse `YYYY-MM-DD`.
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.splitn(3, '-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        let date = Self { year, month, day };
        (Self::from_days(date.to_days()) == date).then_some(date)
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_round_trips_and_does_arithmetic() {
        let d = LocalDate::new(2026, 12, 11);
        assert_eq!(LocalDate::from_days(d.to_days()), d);
        assert_eq!(LocalDate::new(1970, 1, 1).to_days(), 0);
        assert_eq!(d.add_days(-11).to_string(), "2026-11-30");
        assert_eq!(LocalDate::new(2024, 3, 1).add_days(-1), LocalDate::new(2024, 2, 29));
        assert_eq!(LocalDate::parse("2026-12-11"), Some(d));
        assert_eq!(LocalDate::parse("2026-02-30"), None);
        assert_eq!(LocalDate::parse("usage"), None);
    }

    #[test]
    fn retention_snaps_to_choices() {
        let c = UsageConfig { retention_days: 20, ..UsageConfig::default() }.normalized();
        assert_eq!(c.retention_days, 14);
        assert_eq!(UsageConfig { retention_days: 0, ..c }.normalized().retention_days, 7);
        assert_eq!(UsageConfig { retention_days: 365, ..c }.normalized().retention_days, 30);
    }

    #[test]
    fn usage_rows_hold_only_a_name_and_seconds() {
        let json = serde_json::to_value(AppUsage { exe: "code.exe".into(), seconds: 60 }).unwrap();
        let keys: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["exe", "seconds"]);
    }
}
