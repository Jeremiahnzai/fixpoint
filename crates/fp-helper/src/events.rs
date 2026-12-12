//! The progress file: one JSON event per line, appended and flushed as it happens. Any
//! thread may emit (DISM reports progress from its own callback).

use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

use fp_model::helper::HelperEvent;

static OUT: OnceLock<Mutex<File>> = OnceLock::new();

/// Sets the progress file. Later calls are ignored.
pub fn init(file: File) {
    let _ = OUT.set(Mutex::new(file));
}

pub fn emit(ev: &HelperEvent) {
    let Some(out) = OUT.get() else { return };
    let Ok(mut line) = serde_json::to_string(ev) else { return };
    line.push('\n');
    let mut f = out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = f.write_all(line.as_bytes());
    let _ = f.flush();
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn step(id: &str) {
    emit(&HelperEvent::Step { step: id.into() });
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn progress(percent: Option<f32>, text: &str) {
    emit(&HelperEvent::Progress { percent, text: text.into() });
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn line(text: &str) {
    emit(&HelperEvent::Line { text: text.into() });
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn health(stage: &str, healthy: Option<bool>, text: &str) {
    emit(&HelperEvent::Health { stage: stage.into(), healthy, text: text.into() });
}
