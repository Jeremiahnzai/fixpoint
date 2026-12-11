use serde::{Deserialize, Serialize};
use specta::Type;

/// Device classification (§5). `UnableToVerify` is an honest answer, not a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DeviceState {
    Ok,
    DriverMissing,
    DriverError { code: u32 },
    Disabled,
    PossiblyOutdated,
    UpdateAvailable,
    UnableToVerify,
    PossibleHardwareFault,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internally_tagged() {
        assert_eq!(
            serde_json::to_value(DeviceState::DriverError { code: 43 }).unwrap(),
            serde_json::json!({"kind": "driverError", "code": 43})
        );
        assert_eq!(
            serde_json::to_value(DeviceState::Disabled).unwrap(),
            serde_json::json!({"kind": "disabled"})
        );
    }
}
