//! Diagnostics engine: sampler, rules, evidence fusion, dependency graph and scoring
//! (spec §6.1, §6.2, §6.5).
//!
//! M2 provides the live sampler and the ring-buffer statistics. Rules and scoring land in
//! M4, dependency graphs in M5. This crate must never depend on Tauri.

pub mod ring;
pub mod sampler;
pub mod stats;

pub use ring::Ring;
pub use sampler::{LiveSampler, SampleSink};
