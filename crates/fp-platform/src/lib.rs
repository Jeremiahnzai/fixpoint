//! Platform adapters (spec §3, §4).
//!
//! Each OS-specific reading sits behind a trait so `fp-engine` and `fp-repair` can be
//! tested headless against [`mock`]. M1 only defines the basic system-identity trait;
//! the metric, device and battery adapters land in M2.

use fp_model::Os;

/// Identity of the machine the app is running on.
pub trait SystemIdentity: Send + Sync {
    fn os(&self) -> Os;
    fn arch(&self) -> &str;
}

/// The adapter for the OS this binary was compiled for.
#[derive(Debug, Default, Clone, Copy)]
pub struct Native;

impl SystemIdentity for Native {
    fn os(&self) -> Os {
        Os::current()
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }
}

/// Deterministic adapters for tests. Never used to present data as real.
pub mod mock {
    use super::SystemIdentity;
    use fp_model::Os;

    #[derive(Debug, Clone)]
    pub struct MockSystem {
        pub os: Os,
        pub arch: String,
    }

    impl SystemIdentity for MockSystem {
        fn os(&self) -> Os {
            self.os
        }

        fn arch(&self) -> &str {
            &self.arch
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_matches_compile_target() {
        assert_eq!(Native.arch(), std::env::consts::ARCH);
        assert_eq!(Native.os(), Os::current());
    }

    #[test]
    fn mock_returns_what_it_was_given() {
        let m = mock::MockSystem {
            os: Os::Linux,
            arch: "aarch64".into(),
        };
        assert_eq!(m.os(), Os::Linux);
        assert_eq!(m.arch(), "aarch64");
    }
}
