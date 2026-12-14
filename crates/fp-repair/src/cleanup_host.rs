//! The real machine behind the uninstall queue and junk cleaning: platform probes for
//! reading and in-app work, `fp-helper` for anything that needs administrator permission.

use std::path::Path;
use std::sync::Arc;

use fp_engine::cleanup::{find_leftovers, LeftoverQuery};
use fp_model::helper::HelperRequest;
use fp_model::{Availability, DriveSpace, LeftoverFolder, RecycleOutcome};
use fp_platform::{AppId, Platform, TempClean};

use crate::cleanup::CleanHost;
use crate::host::{ActionSink, HostError};
use crate::system::HelperRunner;
use crate::uninstall::{QueuedApp, UninstallHost};
use crate::verify::ActionReport;

/// Entries read at most when sizing one leftover folder.
const LEFTOVER_ENTRIES: u64 = 200_000;

pub struct CleanupSystem {
    platform: Arc<dyn Platform>,
    runner: Box<dyn HelperRunner>,
}

impl CleanupSystem {
    pub fn new(platform: Arc<dyn Platform>, runner: Box<dyn HelperRunner>) -> Self {
        Self { platform, runner }
    }
}

impl UninstallHost for CleanupSystem {
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        self.runner.run(req, elevate, sink)
    }

    fn remove_store(&self, full_name: &str) -> Result<(), String> {
        self.platform.cleanup_probe().remove_store_app(full_name)
    }

    fn installed(&self, id: &AppId) -> Availability<bool> {
        self.platform.cleanup_probe().installed(id)
    }

    /// Only when the list of apps still installed could be read: without it, a folder
    /// another app still uses might be offered.
    fn leftovers(&self, app: &QueuedApp) -> Vec<LeftoverFolder> {
        let mut probe = self.platform.cleanup_probe();
        let Availability::Value(inv) = probe.inventory(false) else { return Vec::new() };
        let still: Vec<String> = inv.apps.into_iter().filter_map(|a| a.install_location).collect();
        let query = LeftoverQuery {
            name: &app.name,
            publisher: app.publisher.as_deref(),
            install_location: app.install_location.as_deref(),
            still_installed: &still,
        };
        find_leftovers(&query, &probe.leftover_roots(), LEFTOVER_ENTRIES)
    }
}

impl CleanHost for CleanupSystem {
    fn space(&self) -> Availability<DriveSpace> {
        self.platform.cleanup_probe().drive_space()
    }

    fn clean_user_temp(&self) -> Result<TempClean, String> {
        self.platform.cleanup_probe().clean_user_temp()
    }

    fn recycle(&self, path: &Path) -> RecycleOutcome {
        self.platform.cleanup_probe().recycle(path)
    }

    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        self.runner.run(req, elevate, sink)
    }
}
