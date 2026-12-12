//! Driver versions and dates as the OS, Windows Update and INF files write them.

use std::fmt;

/// `a.b.c.d`. Missing parts count as 0, so `1.2` equals `1.2.0.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 4]);

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        let parts: Vec<&str> = s.trim().split('.').collect();
        if parts.is_empty() || parts.len() > 4 {
            return None;
        }
        let mut v = [0u32; 4];
        for (slot, p) in v.iter_mut().zip(&parts) {
            if p.is_empty() || p.len() > 10 || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = p.parse().ok()?;
        }
        Some(Version(v))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.0;
        write!(f, "{a}.{b}.{c}.{d}")
    }
}

/// `YYYY-MM-DD` from a day count since 1970-01-01 (Howard Hinnant's civil-from-days).
pub fn iso_from_days(days: i64) -> Option<String> {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (1980..=2200).contains(&year).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// An OLE Automation date (days since 1899-12-30, as Windows Update reports driver dates).
pub fn iso_from_ole(days: f64) -> Option<String> {
    if !days.is_finite() {
        return None;
    }
    const OLE_TO_UNIX_DAYS: i64 = 25_569;
    iso_from_days(days.floor() as i64 - OLE_TO_UNIX_DAYS)
}

/// A FILETIME (100 ns ticks since 1601-01-01), as device properties store driver dates.
pub fn iso_from_filetime(ticks: u64) -> Option<String> {
    const TICKS_PER_DAY: u64 = 864_000_000_000;
    const DAYS_1601_TO_1970: i64 = 134_774;
    iso_from_days(i64::try_from(ticks / TICKS_PER_DAY).ok()? - DAYS_1601_TO_1970)
}

/// An INF `DriverVer` date, `MM/DD/YYYY`, as `YYYY-MM-DD`.
pub fn iso_from_inf(s: &str) -> Option<String> {
    let mut it = s.trim().split('/');
    let (m, d, y) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() {
        return None;
    }
    let (m, d, y): (u32, u32, u32) = (m.trim().parse().ok()?, d.trim().parse().ok()?, y.trim().parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (1980..=2200).contains(&y)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Windows Update driver titles end in the version: "Intel - System - 3.1.0.4101".
pub fn version_from_title(title: &str) -> Option<String> {
    let last = title.rsplit(" - ").next()?;
    Version::parse(last).filter(|_| last.contains('.')).map(|_| last.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("10.0.19041.1") > v("9.99.99999.9"));
        assert!(v("3.1.0.4101") > v("3.1.0.999"));
        assert_eq!(v("1.2"), v("1.2.0.0"));
        assert_eq!(v("7.6.1.55").to_string(), "7.6.1.55");
        for bad in ["", "1..2", "1.2.3.4.5", "a.b", "1.2 & x", "-1"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn dates() {
        assert_eq!(iso_from_ole(43_531.0).as_deref(), Some("2019-03-07"));
        assert_eq!(iso_from_filetime(127_953_216_000_000_000).as_deref(), Some("2006-06-21"));
        assert_eq!(iso_from_inf("3/7/2019").as_deref(), Some("2019-03-07"));
        assert_eq!(iso_from_inf("06/21/2006").as_deref(), Some("2006-06-21"));
        assert_eq!(iso_from_inf("13/01/2020"), None);
        assert_eq!(iso_from_ole(f64::NAN), None);
    }

    #[test]
    fn title_versions() {
        assert_eq!(version_from_title("Intel - System - 3/7/2019 12:00:00 AM - 3.1.0.4101").as_deref(), Some("3.1.0.4101"));
        assert_eq!(version_from_title("Wacom Technology - SoftwareComponent - 7.6.1.55").as_deref(), Some("7.6.1.55"));
        assert_eq!(version_from_title("Some driver"), None);
    }
}
