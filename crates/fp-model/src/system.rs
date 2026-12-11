use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Os {
    Windows,
    Linux,
    Macos,
    Other,
}

impl Os {
    pub fn current() -> Self {
        match std::env::consts::OS {
            "windows" => Self::Windows,
            "linux" => Self::Linux,
            "macos" => Self::Macos,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityLevel {
    Full,
    Partial,
    ReadOnly,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub feature: String,
    pub platform: Os,
    pub level: CapabilityLevel,
    pub note: String,
}

/// What the main app is allowed to do. It never runs elevated (H2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PrivilegeMode {
    /// Standard user; privileged work would go through `fp-helper` after consent.
    StandardUser,
    /// No repair path is available in this build; the app only reads.
    ReadOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BuildKind {
    Debug,
    Release,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: Os,
    pub arch: String,
    pub privilege: PrivilegeMode,
    pub build: BuildKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_os_is_known_on_supported_targets() {
        let os = Os::current();
        if cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            assert_ne!(os, Os::Other);
        }
    }
}
