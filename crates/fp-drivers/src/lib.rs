//! Driver updates from official sources only (H4, spec §6.6, M7).
//!
//! - [`gate`]: the trust gate. Pure logic, tested on every OS.
//! - [`inf`], [`version`]: reading what a package says about itself.
//! - [`progress`]: download progress that never shows a made-up number.
//! - [`book`]: this session's candidates, in memory (H1).
//! - [`overlay`]: update states in the device list.
//! - `windows`: the Windows Update source, catalog and signature checks, protected staging
//!   folders and device properties. The app uses the search; the elevated helper uses the
//!   rest.

pub mod book;
pub mod gate;
pub mod inf;
pub mod overlay;
pub mod progress;
pub mod version;

#[cfg(windows)]
pub mod windows;

/// One driver update a source lists for this PC.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub update_id: String,
    pub title: String,
    pub hardware_id: String,
    pub provider: Option<String>,
    pub class: Option<String>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    pub size_bytes: Option<f64>,
}

/// Why a search or download didn't produce a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceError {
    /// No network, a proxy or firewall, or the service is down.
    Unreachable(String),
    /// A download started but didn't finish.
    Interrupted(String),
    Failed(String),
}

impl SourceError {
    pub fn message(&self) -> &str {
        match self {
            Self::Unreachable(m) | Self::Interrupted(m) | Self::Failed(m) => m,
        }
    }
}

/// A driver source the app searches (spec §6.6 v1: Windows Update on Windows).
pub trait Catalog: Send + Sync {
    fn source(&self) -> fp_model::DriverSource;
    /// `Err` with the reason when this source can't be used on this PC (H8).
    fn available(&self) -> Result<(), String>;
    fn search(&self) -> Result<Vec<Listed>, SourceError>;
}

/// No driver source on this OS in v1.
pub struct NoCatalog;

impl Catalog for NoCatalog {
    fn source(&self) -> fp_model::DriverSource {
        fp_model::DriverSource::WindowsUpdate
    }

    fn available(&self) -> Result<(), String> {
        Err("Driver updates come from Windows Update, so FixPoint offers them on Windows only in this version. On Linux, your distribution's updates and fwupd keep drivers and firmware current.".into())
    }

    fn search(&self) -> Result<Vec<Listed>, SourceError> {
        Err(SourceError::Failed(self.available().unwrap_err()))
    }
}

/// Windows Update, searched as the signed-in user (no elevation needed).
#[cfg(windows)]
pub struct WindowsUpdate;

#[cfg(windows)]
impl Catalog for WindowsUpdate {
    fn source(&self) -> fp_model::DriverSource {
        fp_model::DriverSource::WindowsUpdate
    }

    fn available(&self) -> Result<(), String> {
        Ok(())
    }

    fn search(&self) -> Result<Vec<Listed>, SourceError> {
        windows::wua::search()
    }
}

/// The source for this OS.
#[cfg(windows)]
pub fn default_catalog() -> Box<dyn Catalog> {
    Box::new(WindowsUpdate)
}

/// The source for this OS.
#[cfg(not(windows))]
pub fn default_catalog() -> Box<dyn Catalog> {
    Box::new(NoCatalog)
}
