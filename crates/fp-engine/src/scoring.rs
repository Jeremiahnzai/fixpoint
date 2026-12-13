//! Priority, category grades and the overall grade (spec §6.2).
//!
//! ```text
//! priority   = severity/5 × (0.35·evidence + 0.25·persistence + 0.40·user_impact)
//! category   = Critical if any High/Critical finding has confidence ≥ 0.6
//!              Attention if any finding is ≥ Medium, or there are ≥ 2 Low findings
//!              Healthy otherwise — but only if at least one of its checks ran
//! overall    = worst graded category, with the reasons that drove it
//! ```

use fp_model::{
    Bottleneck, Category, CategoryResult, CategoryStatus, CheckResult, CheckStatus, Finding, Grade, Severity,
};

use crate::config::Scoring;

fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn priority(severity: Severity, evidence: f64, persistence: f64, user_impact: f64, w: &Scoring) -> f32 {
    let mix = w.evidence * unit(evidence) + w.persistence * unit(persistence) + w.user_impact * unit(user_impact);
    (f64::from(severity.score()) / 5.0 * mix) as f32
}

/// Grade of one category's findings. An empty list is Healthy; the caller decides whether
/// the category was checked at all.
pub fn category_grade<'a>(findings: impl IntoIterator<Item = &'a Finding>, critical_confidence: f64) -> Grade {
    let mut lows = 0;
    let mut grade = Grade::Healthy;
    for f in findings {
        match f.severity {
            Severity::High | Severity::Critical if f64::from(f.confidence) >= critical_confidence => {
                return Grade::Critical;
            }
            Severity::Medium | Severity::High | Severity::Critical => grade = Grade::Attention,
            Severity::Low => lows += 1,
            Severity::Info => {}
        }
    }
    if lows >= 2 {
        Grade::Attention
    } else {
        grade
    }
}

fn by_priority(mut v: Vec<&Finding>) -> Vec<&Finding> {
    v.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    v
}

fn not_checked_reason(category: Category, unavailable: &[&str]) -> String {
    match (category, unavailable.is_empty()) {
        (Category::DriversDevices, true) => "Device checks didn't run in this scan".into(),
        (Category::SecurityPosture, true) => "Security settings aren't checked in this version".into(),
        (_, true) => "No check for this category ran".into(),
        (_, false) => unavailable.join("; "),
    }
}

/// One result per category, in `Category::ALL` order.
pub fn grade_categories(findings: &[Finding], checks: &[CheckResult], critical_confidence: f64) -> Vec<CategoryResult> {
    Category::ALL
        .iter()
        .map(|&category| {
            let mine: Vec<&CheckResult> = checks.iter().filter(|c| c.category == category).collect();
            let ran = mine.iter().any(|c| !matches!(c.status, CheckStatus::Unavailable { .. }));
            if !ran {
                let reasons: Vec<&str> = mine
                    .iter()
                    .filter_map(|c| match &c.status {
                        CheckStatus::Unavailable { reason } => Some(reason.as_str()),
                        _ => None,
                    })
                    .collect();
                let status = CategoryStatus::NotChecked { reason: not_checked_reason(category, &reasons) };
                return CategoryResult { category, status };
            }
            let found = by_priority(findings.iter().filter(|f| f.category == category).collect());
            let grade = category_grade(found.iter().copied(), critical_confidence);
            // The findings explain the grade; a passed check's summary only explains "Healthy".
            let reasons = if found.is_empty() {
                mine.iter()
                    .filter_map(|c| match &c.status {
                        CheckStatus::Passed { summary } => Some(summary.clone()),
                        _ => None,
                    })
                    .take(3)
                    .collect()
            } else {
                found.iter().map(|f| f.title.clone()).take(3).collect()
            };
            CategoryResult { category, status: CategoryStatus::Graded { grade, reasons } }
        })
        .collect()
}

/// The worst graded category's grade and the reasons behind it, or `None` if nothing could
/// be graded. Categories that weren't checked are named, never counted as healthy.
pub fn overall(categories: &[CategoryResult], findings: &[Finding]) -> (Option<Grade>, Vec<String>) {
    let graded = categories.iter().filter_map(|c| match &c.status {
        CategoryStatus::Graded { grade, .. } => Some((c.category, *grade)),
        CategoryStatus::NotChecked { .. } => None,
    });
    let worst = graded.clone().map(|(_, g)| g).max();
    let mut reasons: Vec<String> = match worst {
        None => vec!["No check could run on this device".into()],
        Some(Grade::Healthy) => {
            let n = graded.count();
            vec![format!("No problems found in the {n} categories checked")]
        }
        Some(w) => {
            let driving: Vec<Category> = graded.filter(|(_, g)| *g == w).map(|(c, _)| c).collect();
            by_priority(findings.iter().filter(|f| driving.contains(&f.category) && f.severity >= Severity::Low).collect())
                .into_iter()
                .take(3)
                .map(|f| format!("{} ({})", f.title, f.category.label()))
                .collect()
        }
    };
    let skipped: Vec<&str> = categories
        .iter()
        .filter(|c| matches!(c.status, CategoryStatus::NotChecked { .. }))
        .map(|c| c.category.label())
        .collect();
    if !skipped.is_empty() && worst.is_some() {
        reasons.push(format!("Not checked: {}", skipped.join(", ")));
    }
    (worst, reasons)
}

/// What most likely slows the PC: the highest-priority performance finding (§6.1).
pub fn bottleneck(findings: &[Finding]) -> Option<Bottleneck> {
    let kind = |id: &str| match id.split(['.', ':']).next() {
        Some("cpu") => Some(Bottleneck::Cpu),
        Some("memory") => Some(Bottleneck::Memory),
        Some("disk") => Some(Bottleneck::Storage),
        Some("power" | "thermal") => Some(Bottleneck::ThermalPower),
        Some("startup") => Some(Bottleneck::StartupLoad),
        _ => None,
    };
    by_priority(findings.iter().filter(|f| f.severity >= Severity::Low).collect())
        .into_iter()
        .find_map(|f| kind(&f.id))
}

#[cfg(test)]
#[path = "scoring_tests.rs"]
mod tests;
