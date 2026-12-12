//! Download progress (M7): a percentage only when the total size is known, and speed and
//! time left only once the speed has been steady for a few seconds. Anything less is shown
//! as bytes so far, never as a made-up number (H8).

use std::collections::VecDeque;

/// How far back the speed is measured.
const WINDOW_S: f64 = 6.0;
/// The window must span at least this long before a speed is shown.
const MIN_SPAN_S: f64 = 3.0;
/// Each one-second slice's speed must be within this share of the average.
const MAX_SPREAD: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    pub done: f64,
    pub total: Option<f64>,
    pub percent: Option<f32>,
    pub bytes_per_s: Option<f64>,
    pub eta_s: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Meter {
    samples: VecDeque<(f64, f64)>,
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `done` bytes at time `t_s` (seconds from any fixed start).
    pub fn update(&mut self, t_s: f64, done: f64, total: Option<f64>) -> Snapshot {
        let total = total.filter(|t| t.is_finite() && *t > 0.0);
        if self.samples.back().is_some_and(|&(_, d)| done < d) {
            // The byte count went backwards (a retry); start measuring again.
            self.samples.clear();
        }
        self.samples.push_back((t_s, done));
        while self.samples.front().is_some_and(|&(t, _)| t_s - t > WINDOW_S) {
            self.samples.pop_front();
        }
        let percent = total.map(|t| ((done / t).clamp(0.0, 1.0) * 100.0) as f32);
        let bytes_per_s = self.steady_speed();
        let eta_s = match (total, bytes_per_s) {
            (Some(t), Some(s)) if t >= done => Some((t - done) / s),
            _ => None,
        };
        Snapshot { done, total, percent, bytes_per_s, eta_s }
    }

    fn steady_speed(&self) -> Option<f64> {
        let (&(t0, d0), &(t1, d1)) = (self.samples.front()?, self.samples.back()?);
        let span = t1 - t0;
        if span < MIN_SPAN_S {
            return None;
        }
        let average = (d1 - d0) / span;
        if average <= 0.0 {
            return None;
        }
        // Speeds over roughly one-second slices must all be close to the average.
        let mut slices = Vec::new();
        let mut start = (t0, d0);
        for &(t, d) in self.samples.iter().skip(1) {
            if t - start.0 >= 1.0 {
                slices.push((d - start.1) / (t - start.0));
                start = (t, d);
            }
        }
        let steady = slices.len() >= 2 && slices.iter().all(|s| (s - average).abs() <= average * MAX_SPREAD);
        steady.then_some(average)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(m: &mut Meter, points: &[(f64, f64)], total: Option<f64>) -> Snapshot {
        let mut last = None;
        for &(t, d) in points {
            last = Some(m.update(t, d, total));
        }
        last.unwrap()
    }

    #[test]
    fn no_percent_without_a_known_size() {
        let s = Meter::new().update(1.0, 5_000.0, None);
        assert_eq!(s.percent, None);
        assert_eq!(s.eta_s, None);
        assert_eq!(Meter::new().update(1.0, 5_000.0, Some(0.0)).percent, None, "a zero size isn't a known size");
    }

    #[test]
    fn percent_as_soon_as_the_size_is_known() {
        let s = Meter::new().update(0.5, 250.0, Some(1_000.0));
        assert_eq!(s.percent, Some(25.0));
        assert_eq!(s.bytes_per_s, None, "no speed from one sample");
    }

    #[test]
    fn speed_and_time_left_only_once_steady() {
        let mut m = Meter::new();
        let early = feed(&mut m, &[(0.0, 0.0), (1.0, 1_000.0), (2.0, 2_000.0)], Some(10_000.0));
        assert_eq!(early.bytes_per_s, None, "under 3 s of data");
        let steady = feed(&mut m, &[(3.0, 3_000.0), (4.0, 4_000.0)], Some(10_000.0));
        assert_eq!(steady.bytes_per_s, Some(1_000.0));
        assert_eq!(steady.eta_s, Some(6.0));
    }

    #[test]
    fn a_bursty_download_shows_no_speed() {
        let mut m = Meter::new();
        let s = feed(&mut m, &[(0.0, 0.0), (1.0, 100.0), (2.0, 5_000.0), (3.0, 5_100.0), (4.0, 12_000.0)], Some(50_000.0));
        assert_eq!(s.bytes_per_s, None);
        assert_eq!(s.eta_s, None);
        assert!(s.percent.is_some());
    }

    #[test]
    fn speed_without_a_size_has_no_time_left() {
        let mut m = Meter::new();
        let s = feed(&mut m, &[(0.0, 0.0), (1.0, 500.0), (2.0, 1_000.0), (3.0, 1_500.0), (4.0, 2_000.0)], None);
        assert_eq!(s.bytes_per_s, Some(500.0));
        assert_eq!(s.eta_s, None);
    }
}
