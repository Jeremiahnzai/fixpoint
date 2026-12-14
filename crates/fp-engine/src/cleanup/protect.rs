//! Protected apps: runtimes, hardware helpers, security software, FixPoint and parts of
//! Windows are never listed as unused and can't be uninstalled from FixPoint.

use fp_model::Protection;

use super::{CleanupConfig, ProtectRule};

/// The first rule in `cleanup.toml` that matches the app, if any. `family` is a Store app's
/// package family name.
pub fn protection(cfg: &CleanupConfig, name: &str, publisher: Option<&str>, family: Option<&str>) -> Option<Protection> {
    let name = name.to_lowercase();
    let publisher = publisher.map(str::to_lowercase);
    let family = family.map(str::to_lowercase);
    cfg.protect
        .iter()
        .find(|r| matches(r, &name, publisher.as_deref(), family.as_deref()))
        .map(|r| Protection { kind: r.kind, reason: r.reason.clone() })
}

fn matches(rule: &ProtectRule, name: &str, publisher: Option<&str>, family: Option<&str>) -> bool {
    if family.is_some_and(|f| rule.families.iter().any(|p| f.starts_with(p.as_str()))) {
        return true;
    }
    if rule.names.is_empty() && rule.publishers.is_empty() {
        return false;
    }
    let name_ok = rule.names.is_empty() || rule.names.iter().any(|w| has_word(name, w));
    let publisher_ok =
        rule.publishers.is_empty() || publisher.is_some_and(|p| rule.publishers.iter().any(|w| has_word(p, w)));
    name_ok && publisher_ok
}

/// `needle` appears in `hay` starting at a word boundary, so "eset" matches "ESET Security"
/// but not "Password Reset", and "driver" also matches "Drivers".
pub(super) fn has_word(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        let starts_word = needle.chars().next().is_some_and(|c| !c.is_alphanumeric());
        starts_word || hay[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric())
    })
}
