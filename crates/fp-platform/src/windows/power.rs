//! Live battery state through `GetSystemPowerStatus` (cheap; safe to call every second).

use fp_model::{Availability, BatteryReading, PowerSource};

#[repr(C)]
#[derive(Default)]
struct SystemPowerStatus {
    ac_line_status: u8,
    battery_flag: u8,
    battery_life_percent: u8,
    system_status_flag: u8,
    battery_life_time: u32,
    #[allow(dead_code)] // written by the OS, not used
    battery_full_life_time: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
}

const NO_SYSTEM_BATTERY: u8 = 128;
const UNKNOWN_STATUS: u8 = 255;
const CHARGING: u8 = 8;
const UNKNOWN_TIME: u32 = u32::MAX;

fn status() -> Option<SystemPowerStatus> {
    let mut s = SystemPowerStatus::default();
    // SAFETY: `s` is a valid, correctly laid out out-parameter.
    let ok = unsafe { GetSystemPowerStatus(&mut s) } != 0;
    ok.then_some(s)
}

/// Battery saver ("Energy saver" on Windows 11) is on.
const SAVER_ON: u8 = 1;

/// `(saver on, on AC power)` for the scan's power check.
pub(crate) fn saver_and_ac() -> (Availability<bool>, Availability<bool>) {
    let Some(s) = status() else {
        let e = || Availability::Error("Windows didn't return the power status".into());
        return (e(), e());
    };
    let on_ac = match s.ac_line_status {
        0 => Availability::Value(false),
        1 => Availability::Value(true),
        _ => Availability::Error("Windows reports the power source as unknown".into()),
    };
    (Availability::Value(s.system_status_flag & SAVER_ON != 0), on_ac)
}

pub(crate) fn has_battery() -> bool {
    status().is_some_and(|s| s.battery_flag != NO_SYSTEM_BATTERY && s.battery_flag != UNKNOWN_STATUS)
}

pub(crate) fn battery_now() -> Availability<BatteryReading> {
    let Some(s) = status() else {
        return Availability::Error("Windows didn't return the power status".into());
    };
    interpret(&s)
}

fn interpret(s: &SystemPowerStatus) -> Availability<BatteryReading> {
    if s.battery_flag == NO_SYSTEM_BATTERY {
        return Availability::not_supported("No battery detected");
    }
    if s.battery_flag == UNKNOWN_STATUS || s.battery_life_percent == UNKNOWN_STATUS {
        return Availability::Error("Windows reports the battery status as unknown".into());
    }
    let power_source = match s.ac_line_status {
        0 => PowerSource::Battery,
        1 => PowerSource::Ac,
        _ => PowerSource::Unknown,
    };
    Availability::Value(BatteryReading {
        percent: f64::from(s.battery_life_percent.min(100)),
        charging: s.battery_flag & CHARGING != 0,
        power_source,
        seconds_remaining: (power_source == PowerSource::Battery && s.battery_life_time != UNKNOWN_TIME)
            .then_some(s.battery_life_time),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(ac: u8, flag: u8, pct: u8, secs: u32) -> SystemPowerStatus {
        SystemPowerStatus {
            ac_line_status: ac,
            battery_flag: flag,
            battery_life_percent: pct,
            battery_life_time: secs,
            ..Default::default()
        }
    }

    #[test]
    fn desktop_without_battery_is_not_supported() {
        assert!(matches!(interpret(&st(1, 128, 255, UNKNOWN_TIME)), Availability::NotSupported { .. }));
    }

    #[test]
    fn unknown_status_is_an_error_not_zero() {
        assert!(matches!(interpret(&st(1, 255, 255, UNKNOWN_TIME)), Availability::Error(_)));
    }

    #[test]
    fn charging_on_ac_has_no_time_estimate() {
        let Availability::Value(b) = interpret(&st(1, 8, 64, 5000)) else { panic!() };
        assert!(b.charging);
        assert_eq!(b.power_source, PowerSource::Ac);
        assert_eq!(b.seconds_remaining, None);
        assert_eq!(b.percent, 64.0);
    }

    #[test]
    fn discharging_reports_os_estimate_only() {
        let Availability::Value(b) = interpret(&st(0, 0, 40, 7200)) else { panic!() };
        assert_eq!(b.seconds_remaining, Some(7200));
        let Availability::Value(b) = interpret(&st(0, 0, 40, UNKNOWN_TIME)) else { panic!() };
        assert_eq!(b.seconds_remaining, None);
    }
}
