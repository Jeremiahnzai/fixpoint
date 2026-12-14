//! Repair planner, policy checks, orchestrator and verification (spec §6.4, M6).
//!
//! A run goes `Proposed → Consented → RecoveryCreated → Running → Verifying → Finished`
//! ([`machine`]). [`policy`] refuses unknown plans, bad targets, high-risk work and runs
//! without consent; [`run::run`] creates a restore point first for medium-risk plans (H5),
//! runs one allowlisted `fp-helper` action, re-reads the plan's diagnostic and labels the
//! outcome through [`verify`], the only place a "verified fixed" outcome can come from (H7).
//!
//! Cleanup & Unused Apps: [`uninstall::run_queue`] (restore point first, each app's own
//! uninstaller, a fresh lookup after) and [`cleanup`] (junk files, leftover folders).
//!
//! This crate must never depend on Tauri.

pub mod cleanup;
pub mod cleanup_host;
pub mod host;
pub mod launch;
pub mod machine;
pub mod offers;
pub mod plans;
pub mod policy;
pub mod run;
pub mod session;
pub mod system;
pub mod system_drivers;
pub mod system_firmware;
pub mod uninstall;
pub mod verify;

pub use cleanup::{clean_junk, recycle_leftovers, CleanHost};
pub use cleanup_host::CleanupSystem;
pub use host::{ActionSink, HostError, Probe, RepairHost, Target};
pub use launch::Launcher;
pub use offers::{guides, offer_for, offers};
pub use policy::Consent;
pub use run::{run, Request, RunIo};
pub use session::Session;
pub use system::{startup_key, HelperRunner, SystemHost};
pub use uninstall::{run_queue, QueueResult, QueuedApp, UninstallHost, UninstallIo};
pub use verify::{ActionReport, CheckState, Reading, Verified};
