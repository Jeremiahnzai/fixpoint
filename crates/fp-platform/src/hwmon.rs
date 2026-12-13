//! Linux temperatures and fans from `/sys/class/hwmon` (spec §9: Partial, `hwmon`). Each chip
//! directory has a `name` and `temp<N>_input` (millidegrees Celsius), `temp<N>_label`,
//! `temp<N>_crit` and `fan<N>_input` (RPM) files. Read-only; no driver is loaded or asked.

use std::fs;
use std::path::Path;

use crate::health::{kind_from_name, plausible_c, Fan, SensorKind, Temperature};

const SOURCE: &str = "/sys/class/hwmon";

/// CPU chips list every core; one package-level reading says the same thing. The first label
/// prefix found wins. AMD's `Tctl` can carry a fixed offset on older Ryzen chips, so `Tdie`
/// comes first.
const CPU_SUMMARY: [&str; 4] = ["Tdie", "Package id", "Tctl", "CPU"];

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn number(path: &Path) -> Option<f64> {
    text(path)?.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Indexes `N` of the `<prefix><N>_input` files in a chip directory, sorted.
fn indexes(dir: &Path, prefix: &str) -> Vec<u32> {
    let mut out: Vec<u32> = fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.strip_prefix(prefix)?.strip_suffix("_input")?.parse().ok()
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_unstable();
    out
}

/// One chip's temperatures, CPU chips reduced to their package-level reading.
fn chip_temperatures(dir: &Path, chip: &str) -> Vec<Temperature> {
    let kind = kind_from_name(chip);
    let mut list: Vec<(String, Temperature)> = Vec::new();
    for n in indexes(dir, "temp") {
        let Some(c) = number(&dir.join(format!("temp{n}_input"))).map(|m| m / 1000.0) else { continue };
        if !plausible_c(c) {
            continue;
        }
        let raw_label = text(&dir.join(format!("temp{n}_label"))).unwrap_or_default();
        let critical_c = number(&dir.join(format!("temp{n}_crit")))
            .map(|m| m / 1000.0)
            .filter(|c| plausible_c(*c));
        let label = if raw_label.is_empty() { format!("{chip} sensor {n}") } else { format!("{raw_label} ({chip})") };
        let kind = if kind == SensorKind::Board { kind_from_name(&raw_label) } else { kind };
        list.push((raw_label, Temperature { label, kind, celsius: c, critical_c, source: SOURCE }));
    }
    if kind != SensorKind::Cpu || list.len() <= 1 {
        return list.into_iter().map(|(_, t)| t).collect();
    }
    if let Some(prefix) = CPU_SUMMARY.iter().find(|p| list.iter().any(|(l, _)| l.starts_with(**p))) {
        return list.into_iter().filter(|(l, _)| l.starts_with(*prefix)).map(|(_, t)| t).collect();
    }
    // No package reading: keep the hottest core, named as such.
    list.into_iter()
        .map(|(_, t)| t)
        .reduce(|a, b| if b.celsius > a.celsius { b } else { a })
        .map(|mut t| {
            t.label = format!("Hottest core ({chip})");
            vec![t]
        })
        .unwrap_or_default()
}

fn chip_fans(dir: &Path, chip: &str) -> Vec<Fan> {
    indexes(dir, "fan")
        .into_iter()
        .filter_map(|n| {
            let rpm = number(&dir.join(format!("fan{n}_input")))?;
            // 65535 and similar mean "no tachometer signal", not a speed.
            if !(0.0..20_000.0).contains(&rpm) {
                return None;
            }
            let label = text(&dir.join(format!("fan{n}_label"))).map_or_else(|| format!("Fan {n} ({chip})"), |l| format!("{l} ({chip})"));
            Some(Fan { label, rpm })
        })
        .collect()
}

/// Every chip under `root` (normally `/sys/class/hwmon`), in directory order.
pub(crate) fn read(root: &Path) -> (Vec<Temperature>, Vec<Fan>) {
    let mut dirs: Vec<_> = fs::read_dir(root).map(|it| it.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    dirs.sort();
    let (mut temps, mut fans) = (Vec::new(), Vec::new());
    for dir in dirs {
        let chip = text(&dir.join("name")).unwrap_or_else(|| "hwmon".into());
        temps.extend(chip_temperatures(&dir, &chip));
        fans.extend(chip_fans(&dir, &chip));
    }
    (temps, fans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Tree(PathBuf);

    impl Tree {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("fp-hwmon-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn chip(&self, dir: &str, files: &[(&str, &str)]) {
            let d = self.0.join(dir);
            fs::create_dir_all(&d).unwrap();
            for (name, value) in files {
                fs::write(d.join(name), format!("{value}\n")).unwrap();
            }
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_package_drive_and_fans() {
        let t = Tree::new("a");
        t.chip(
            "hwmon0",
            &[
                ("name", "coretemp"),
                ("temp1_input", "71000"),
                ("temp1_label", "Package id 0"),
                ("temp1_crit", "100000"),
                ("temp2_input", "69000"),
                ("temp2_label", "Core 0"),
                ("temp3_input", "73000"),
                ("temp3_label", "Core 1"),
            ],
        );
        t.chip("hwmon1", &[("name", "nvme"), ("temp1_input", "38850"), ("temp1_label", "Composite")]);
        t.chip("hwmon2", &[("name", "thinkpad"), ("fan1_input", "2900"), ("fan2_input", "65535"), ("temp1_input", "-128000")]);
        let (temps, fans) = read(&t.0);
        assert_eq!(temps.len(), 2, "{temps:?}");
        assert_eq!(temps[0].label, "Package id 0 (coretemp)");
        assert_eq!(temps[0].kind, SensorKind::Cpu);
        assert_eq!(temps[0].critical_c, Some(100.0));
        assert!((temps[0].celsius - 71.0).abs() < 1e-9);
        assert_eq!(temps[1].kind, SensorKind::Drive);
        assert!((temps[1].celsius - 38.85).abs() < 1e-9);
        assert_eq!(fans, vec![Fan { label: "Fan 1 (thinkpad)".into(), rpm: 2900.0 }]);
    }

    #[test]
    fn amd_prefers_tdie_and_cores_reduce_to_the_hottest() {
        let t = Tree::new("b");
        t.chip(
            "hwmon0",
            &[("name", "k10temp"), ("temp1_input", "80000"), ("temp1_label", "Tctl"), ("temp2_input", "60000"), ("temp2_label", "Tdie")],
        );
        t.chip("hwmon1", &[("name", "coretemp"), ("temp2_input", "50000"), ("temp2_label", "Core 0"), ("temp3_input", "58000"), ("temp3_label", "Core 1")]);
        let (temps, _) = read(&t.0);
        assert_eq!(temps.len(), 2, "{temps:?}");
        assert_eq!(temps[0].label, "Tdie (k10temp)");
        assert_eq!(temps[1].label, "Hottest core (coretemp)");
        assert!((temps[1].celsius - 58.0).abs() < 1e-9);
    }

    #[test]
    fn a_missing_tree_reads_as_nothing() {
        let (temps, fans) = read(Path::new("/definitely/not/here"));
        assert!(temps.is_empty() && fans.is_empty());
    }

    #[test]
    fn board_labels_can_name_the_cpu() {
        let t = Tree::new("c");
        t.chip("hwmon0", &[("name", "thinkpad"), ("temp1_input", "55000"), ("temp1_label", "CPU"), ("temp2_input", "40000")]);
        let (temps, _) = read(&t.0);
        assert_eq!(temps[0].kind, SensorKind::Cpu);
        assert_eq!(temps[1].label, "thinkpad sensor 2");
        assert_eq!(temps[1].kind, SensorKind::Board);
    }
}
