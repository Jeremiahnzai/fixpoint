//! Builds a format-neutral document from a scan. Every string passes through the redactor
//! here, so no renderer can leak something redaction should hide.

use fp_model::{
    Availability, Bottleneck, CategoryStatus, CheckStatus, DeviceInfo, Finding, NetworkKind, Redaction, ScanKind,
    ScanReport,
};

use crate::redact::Redactor;
use crate::ReportInput;

pub(crate) enum Block {
    Heading(u8, String),
    Para(String),
    Facts(Vec<(String, String)>),
    List(Vec<String>),
    Table { headers: Vec<&'static str>, rows: Vec<Vec<String>> },
}

pub(crate) struct Builder<'a> {
    r: &'a Redactor,
    blocks: Vec<Block>,
}

impl Builder<'_> {
    pub(crate) fn h(&mut self, level: u8, text: &str) {
        self.blocks.push(Block::Heading(level, self.r.apply(text)));
    }
    pub(crate) fn p(&mut self, text: &str) {
        self.blocks.push(Block::Para(self.r.apply(text)));
    }
    pub(crate) fn facts(&mut self, facts: Vec<(&str, String)>) {
        let facts = facts.into_iter().map(|(k, v)| (k.to_owned(), self.r.apply(&v))).collect();
        self.blocks.push(Block::Facts(facts));
    }
    pub(crate) fn list(&mut self, items: &[String]) {
        self.blocks.push(Block::List(items.iter().map(|i| self.r.apply(i)).collect()));
    }
    pub(crate) fn table(&mut self, headers: Vec<&'static str>, rows: Vec<Vec<String>>) {
        let rows = rows.into_iter().map(|row| row.iter().map(|c| self.r.apply(c)).collect()).collect();
        self.blocks.push(Block::Table { headers, rows });
    }
}

fn avail<T>(a: &Availability<T>, show: impl Fn(&T) -> String) -> String {
    match a {
        Availability::Value(v) => show(v),
        Availability::NotSupported { reason } => format!("— ({reason})"),
        Availability::PermissionRequired => "— (needs permission)".into(),
        Availability::Error(e) => format!("— ({e})"),
    }
}

fn gib(bytes: f64) -> String {
    format!("{:.1} GB", bytes / (1024.0 * 1024.0 * 1024.0))
}

pub(crate) fn confidence_label(c: f32) -> &'static str {
    match c {
        c if !c.is_finite() => "Unknown",
        c if c >= 0.75 => "High",
        c if c >= 0.45 => "Medium",
        _ => "Low",
    }
}

fn bottleneck_text(b: Bottleneck) -> &'static str {
    match b {
        Bottleneck::Cpu => "Processor load",
        Bottleneck::Memory => "Memory pressure",
        Bottleneck::Storage => "Disk activity",
        Bottleneck::ThermalPower => "Heat or power settings",
        Bottleneck::StartupLoad => "Startup apps",
    }
}

fn device(b: &mut Builder<'_>, d: &DeviceInfo, redaction: Redaction) {
    let text = |a: &Availability<String>| avail(a, String::clone);
    let host = if redaction.names { "[hidden]".to_owned() } else { text(&d.host_name) };
    let cores = match (&d.physical_cores, &d.logical_cores) {
        (Availability::Value(p), Availability::Value(l)) => format!("{p} cores, {l} threads"),
        (_, l) => avail(l, |l| format!("{l} logical processors")),
    };
    let battery = avail(&d.battery_health, |h| {
        let cycles = h.cycle_count.map(|c| format!(", {c} cycles")).unwrap_or_default();
        format!("{:.0}% of design capacity{cycles}", h.health_percent)
    });
    let network = avail(&d.network_adapters, |list| {
        let kind = |k: NetworkKind| match k {
            NetworkKind::Wifi => "Wi-Fi",
            NetworkKind::Ethernet => "Ethernet",
            NetworkKind::Cellular => "Cellular",
            NetworkKind::Other => "Other",
        };
        let items: Vec<String> = list
            .iter()
            .map(|a| {
                let state = if a.connected { "connected" } else { "not connected" };
                if redaction.network {
                    format!("{} ({state})", kind(a.kind))
                } else {
                    format!("{} – {} ({}, {state})", a.name, a.description, kind(a.kind))
                }
            })
            .collect();
        if items.is_empty() { "None".into() } else { items.join("; ") }
    });
    b.h(2, "This device");
    b.facts(vec![
        ("Computer name", host),
        ("Manufacturer", text(&d.manufacturer)),
        ("Model", text(&d.model)),
        ("Operating system", format!("{} {}", text(&d.os_name), text(&d.os_version))),
        ("Processor", text(&d.cpu_name)),
        ("Cores", cores),
        ("Memory", avail(&d.memory_total_bytes, |m| gib(*m))),
        ("Battery health", battery),
        ("Network adapters", network),
    ]);
}

fn finding(b: &mut Builder<'_>, f: &Finding) {
    b.h(3, &format!("{} · {}", f.severity.label(), f.title));
    b.p(&f.plain_summary);
    b.p(&f.technical_detail);
    let n = f.evidence.len();
    b.facts(vec![
        ("Category", f.category.label().to_owned()),
        ("Confidence", format!("{} ({:.0}%) · {n} signal{}", confidence_label(f.confidence), f.confidence * 100.0, if n == 1 { "" } else { "s" })),
        ("Impact", f.impact.clone()),
        ("Finding ID", f.id.clone()),
    ]);
    let rows = f
        .evidence
        .iter()
        .map(|e| {
            vec![
                e.signal.clone(),
                e.observed.clone(),
                e.threshold.clone().unwrap_or_else(|| "—".into()),
                e.duration_s.map_or_else(|| "—".into(), |d| format!("{d} s")),
                e.source.clone(),
            ]
        })
        .collect();
    b.table(vec!["Signal", "Observed", "Threshold", "Duration", "Source"], rows);
}

pub(crate) fn build(input: &ReportInput<'_>, redaction: Redaction, r: &Redactor) -> Vec<Block> {
    let report: &ScanReport = input.report;
    let mut b = Builder { r, blocks: Vec::new() };
    b.h(1, "FixPoint report");
    let kind = match report.kind {
        ScanKind::Quick => "Quick scan",
        ScanKind::Full => "Full scan",
    };
    b.facts(vec![
        ("Created", input.generated_at.to_owned()),
        ("FixPoint version", input.app_version.to_owned()),
        ("Scan", format!("{kind}, took {:.0} s, judged {} s of performance data", f64::from(report.duration_ms) / 1000.0, report.sampled_s)),
        ("Overall", report.overall.map_or("Not graded", |g| g.label()).to_owned()),
        ("Main slowdown", report.bottleneck.map_or("None found", bottleneck_text).to_owned()),
    ]);
    b.list(&report.overall_reasons);

    device(&mut b, &report.device, redaction);

    b.h(2, "Categories");
    let rows = report
        .categories
        .iter()
        .map(|c| match &c.status {
            CategoryStatus::Graded { grade, reasons } => {
                vec![c.category.label().to_owned(), grade.label().to_owned(), reasons.join("; ")]
            }
            CategoryStatus::NotChecked { reason } => vec![c.category.label().to_owned(), "Not checked".into(), reason.clone()],
        })
        .collect();
    b.table(vec!["Category", "Grade", "Why"], rows);

    b.h(2, &format!("Findings ({})", report.findings.len()));
    if report.findings.is_empty() {
        b.p("No problems were found by the checks that ran.");
    }
    for f in &report.findings {
        finding(&mut b, f);
    }

    b.h(2, "Checks");
    let rows = report
        .checks
        .iter()
        .map(|c| {
            let result = match &c.status {
                CheckStatus::Passed { summary } => format!("Passed: {summary}"),
                CheckStatus::Found { finding_ids } => format!("Found {} issue{}", finding_ids.len(), if finding_ids.len() == 1 { "" } else { "s" }),
                CheckStatus::Unavailable { reason } => format!("Not checked: {reason}"),
            };
            vec![c.title.clone(), c.category.label().to_owned(), result]
        })
        .collect();
    b.table(vec!["Check", "Category", "Result"], rows);

    crate::wifi::section(&mut b, &input.wifi, redaction);

    let mut hidden = Vec::new();
    if redaction.names {
        hidden.push("computer and user names");
    }
    if redaction.paths {
        hidden.push("file paths");
    }
    if redaction.network {
        hidden.push("network names and addresses");
    }
    if redaction.nearby_wifi {
        hidden.push("nearby Wi-Fi networks");
    }
    let hidden = if hidden.is_empty() { "Nothing was hidden.".to_owned() } else { format!("Hidden: {}.", hidden.join(", ")) };
    b.p(&format!("Created on this PC by FixPoint. Nothing was uploaded. {hidden} This report contains no serial numbers or hardware IDs."));
    b.blocks
}
