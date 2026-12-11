//! Diagnostics engine: sampler, rules, evidence fusion, dependency graph and scoring
//! (spec §6.1, §6.2, §6.5).
//!
//! M2: live metrics stream and ring-buffer statistics. M3: the process stream and opt-in
//! screen time. Rules and scoring land in M4, dependency graphs in M5. This crate must
//! never depend on Tauri.

pub mod metrics;
pub mod processes;
pub mod ring;
pub mod stats;
pub mod stream;
pub mod usage;

pub use metrics::{live_sampler, LiveSampler};
pub use processes::{process_stream, ProcessStream};
pub use ring::Ring;
pub use stream::{Sink, Source, Stream};
pub use usage::UsageTracker;
