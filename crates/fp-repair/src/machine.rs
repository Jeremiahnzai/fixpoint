//! The repair lifecycle (§6.4): `Proposed → Consented → RecoveryCreated → Running →
//! Verifying → Finished`. Every transition is appended to the run's log. A run may end
//! early from any phase; it can never skip forward or go back.

use fp_model::{LogLine, RepairPhase};

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

#[derive(Debug)]
pub struct Machine {
    phase: RepairPhase,
    log: Vec<LogLine>,
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

impl Machine {
    pub fn new() -> Self {
        let mut m = Self { phase: RepairPhase::Proposed, log: Vec::new() };
        m.note("Proposed");
        m
    }

    pub fn phase(&self) -> RepairPhase {
        self.phase
    }

    fn next(phase: RepairPhase) -> Option<RepairPhase> {
        use RepairPhase::*;
        match phase {
            Proposed => Some(Consented),
            Consented => Some(RecoveryCreated),
            RecoveryCreated => Some(Running),
            Running => Some(Verifying),
            Verifying => Some(Finished),
            Finished => None,
        }
    }

    /// Moves one phase forward, or straight to `Finished`, and returns the log line.
    pub fn advance(&mut self, to: RepairPhase) -> Result<LogLine, String> {
        let ok = self.phase != RepairPhase::Finished && (to == RepairPhase::Finished || Self::next(self.phase) == Some(to));
        if !ok {
            return Err(format!("A repair can't go from {:?} to {to:?}", self.phase));
        }
        self.phase = to;
        Ok(self.note(&format!("{to:?}")))
    }

    /// Cancelling is allowed before `Running`, and during it only on cancel-safe steps.
    pub fn can_cancel(&self, step_cancel_safe: bool) -> bool {
        match self.phase {
            RepairPhase::Proposed | RepairPhase::Consented | RepairPhase::RecoveryCreated => true,
            RepairPhase::Running => step_cancel_safe,
            RepairPhase::Verifying | RepairPhase::Finished => false,
        }
    }

    /// Appends a line to the run's log and returns it.
    pub fn note(&mut self, text: &str) -> LogLine {
        let line = LogLine { unix_ms: now_ms(), text: text.to_owned() };
        self.log.push(line.clone());
        line
    }

    pub fn into_log(self) -> Vec<LogLine> {
        self.log
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RepairPhase::*;

    #[test]
    fn only_forward_one_step_or_to_finished() {
        let mut m = Machine::new();
        assert!(m.advance(Running).is_err(), "can't skip consent");
        for p in [Consented, RecoveryCreated, Running, Verifying, Finished] {
            m.advance(p).unwrap();
        }
        assert!(m.advance(Finished).is_err());
        let texts: Vec<String> = m.into_log().into_iter().map(|l| l.text).collect();
        assert_eq!(texts, ["Proposed", "Consented", "RecoveryCreated", "Running", "Verifying", "Finished"]);
    }

    #[test]
    fn early_finish_and_cancel_rules() {
        let mut m = Machine::new();
        assert!(m.can_cancel(false));
        m.advance(Consented).unwrap();
        m.advance(RecoveryCreated).unwrap();
        assert!(m.can_cancel(false));
        m.advance(Running).unwrap();
        assert!(!m.can_cancel(false));
        assert!(m.can_cancel(true));
        m.advance(Finished).unwrap();
        assert!(!m.can_cancel(true));
        assert!(m.advance(Consented).is_err());
    }
}
