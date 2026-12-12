//! Evidence fusion (spec §6.1, §6.2). A rule observes several signals; this decides whether
//! they add up to a finding, and how confident it is.
//!
//! `confidence = 1 − Π(1 − wᵢ)` over the signals that fired, `× penalty` if any signal the
//! rule expected was unavailable. A finding is raised when the primary (sustained) signal
//! fired, or when at least two independent signals agree.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalState {
    Fired,
    Quiet,
    /// Expected but couldn't be read: lowers confidence, never counts as evidence.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub id: &'static str,
    /// 0..=1; clamped.
    pub weight: f64,
    pub state: SignalState,
}

impl Signal {
    pub fn new(id: &'static str, weight: f64, state: SignalState) -> Self {
        Self { id, weight, state }
    }

    pub fn from_bool(id: &'static str, weight: f64, fired: bool) -> Self {
        Self::new(id, weight, if fired { SignalState::Fired } else { SignalState::Quiet })
    }
}

fn fired(signals: &[Signal]) -> impl Iterator<Item = &Signal> {
    signals.iter().filter(|s| s.state == SignalState::Fired)
}

pub fn confidence(signals: &[Signal], unavailable_penalty: f64) -> f64 {
    let miss: f64 = fired(signals)
        .map(|s| if s.weight.is_finite() { 1.0 - s.weight.clamp(0.0, 1.0) } else { 1.0 })
        .product();
    let base = if fired(signals).next().is_none() { 0.0 } else { 1.0 - miss };
    if signals.iter().any(|s| s.state == SignalState::Unavailable) {
        base * unavailable_penalty.clamp(0.0, 1.0)
    } else {
        base
    }
}

/// `primary`: the metric stayed above its threshold for the required share of the window.
pub fn should_raise(primary: bool, signals: &[Signal]) -> bool {
    primary || fired(signals).count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use SignalState::*;

    fn s(w: f64, state: SignalState) -> Signal {
        Signal::new("x", w, state)
    }

    #[test]
    fn confidence_table() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert_eq!(confidence(&[], 0.7), 0.0);
        assert_eq!(confidence(&[s(0.6, Quiet)], 0.7), 0.0);
        assert!(close(confidence(&[s(0.6, Fired)], 0.7), 0.6));
        assert!(close(confidence(&[s(0.6, Fired), s(0.5, Fired)], 0.7), 0.8));
        assert!(close(confidence(&[s(0.6, Fired), s(0.5, Unavailable)], 0.7), 0.42));
        assert!(close(confidence(&[s(1.7, Fired)], 0.7), 1.0), "weights are clamped");
        assert_eq!(confidence(&[s(f64::NAN, Fired)], 0.7), 0.0, "a NaN weight adds nothing");
        // More agreeing signals never lower confidence.
        let one = confidence(&[s(0.3, Fired)], 0.7);
        let two = confidence(&[s(0.3, Fired), s(0.3, Fired)], 0.7);
        assert!(two > one && two <= 1.0);
    }

    #[test]
    fn raising_needs_the_primary_or_two_signals() {
        assert!(should_raise(true, &[]));
        assert!(!should_raise(false, &[s(0.2, Fired), s(0.3, Quiet)]));
        assert!(!should_raise(false, &[s(0.2, Fired), s(0.3, Unavailable)]));
        assert!(should_raise(false, &[s(0.2, Fired), s(0.3, Fired)]));
    }
}
