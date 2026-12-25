//! Report export (HTML / Markdown / text) with redaction on by default (spec §7.5, M4).
//!
//! A report is built only from a finished scan held in memory; nothing is uploaded (H1).
//! Every string goes through [`redact::Redactor`] before it reaches a renderer.

mod doc;
mod redact;
mod render;
mod wifi;

use fp_model::{Redaction, ReportFormat, ScanReport, WifiLinkState, WifiView};

pub use redact::Secrets;

/// What a report is made from.
pub struct ReportInput<'a> {
    pub report: &'a ScanReport,
    pub app_version: &'a str,
    /// Local date and time, formatted by the UI in the user's locale.
    pub generated_at: &'a str,
    pub secrets: Secrets,
    pub wifi: WifiInput,
}

/// A reading and how long before the report it was taken.
#[derive(Debug, Clone)]
pub struct Aged<T> {
    pub value: T,
    pub age_s: u64,
}

/// What Wi-Fi Radar holds in memory this session, for the report's Wi-Fi section. Nothing is
/// read for the report itself: without a visit to Wi-Fi Radar the section says so.
#[derive(Debug, Clone, Default)]
pub struct WifiInput {
    /// This PC's connection as last read.
    pub link: Option<Aged<WifiLinkState>>,
    /// The last scan of nearby networks, with its channel survey.
    pub view: Option<Aged<WifiView>>,
}

pub fn render(input: &ReportInput<'_>, format: ReportFormat, redaction: Redaction) -> String {
    let redactor = redact::Redactor::new(redaction, &input.secrets);
    let blocks = doc::build(input, redaction, &redactor);
    match format {
        ReportFormat::Html => render::html(&blocks),
        ReportFormat::Markdown => render::markdown(&blocks),
        ReportFormat::Text => render::text(&blocks),
    }
}

/// Suggested file name, e.g. `FixPoint report.html`.
pub fn file_name(format: ReportFormat) -> String {
    format!("FixPoint report.{}", format.extension())
}

#[cfg(test)]
mod tests;
