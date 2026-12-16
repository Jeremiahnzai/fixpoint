//! Diagnostics engine: sampler, rules, evidence fusion, dependency graph and scoring
//! (spec §6.1, §6.2, §6.5).
//!
//! M2: live metrics stream and ring-buffer statistics. M3: the process stream and opt-in
//! screen time. M4: rules, evidence fusion, scoring and scans. M5: device classification
//! (`devices`) and feature dependency graphs (`graphs`, `features`, `guided`). Cleanup &
//! Unused Apps: protected apps, honest "last used" and leftovers (`cleanup`).
//! This crate must never depend on Tauri.

pub mod cleanup;
pub mod config;
pub mod devices;
pub mod features;
pub mod fusion;
pub mod graphs;
#[cfg(test)]
mod graphs_tests;
pub mod guided;
pub mod metrics;
pub mod processes;
pub mod ring;
pub mod rules;
pub mod scan;
pub mod scoring;
pub mod stats;
pub mod stream;
pub mod timed;
pub mod usage;
pub mod wifi;

pub use config::EngineConfig;
pub use scan::{ScanPlan, Scanner};

pub use metrics::{live_sampler, LiveSampler};
pub use processes::{process_stream, ProcessStream};
pub use ring::Ring;
pub use stream::{Sink, Source, Stream};
pub use usage::UsageTracker;
