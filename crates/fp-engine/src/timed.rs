//! Time-weighted window statistics. Each sample stands for the time since the one before it,
//! so 2 Hz scan samples and 1 Hz live history are counted by duration, not by number.

/// `(unix time in ms, value)`.
pub type Point = (f64, f64);

/// The longest gap one sample can stand for. A longer gap (a pause, a closed view) isn't
/// counted as data.
pub const MAX_GAP_S: f64 = 2.5;

/// Finite points from the last `seconds` before the newest one, oldest first.
pub fn window(points: &[Point], seconds: u32) -> Vec<Point> {
    let mut v: Vec<Point> = points.iter().copied().filter(|(t, x)| t.is_finite() && x.is_finite()).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(end, _)) = v.last() else { return v };
    let start = end - f64::from(seconds) * 1000.0;
    // A point exactly `seconds` old covers time before the window, so it's left out.
    v.retain(|(t, _)| *t > start);
    v
}

/// Seconds each point stands for. The first point gets the same as the second (or 1 s alone).
fn weights(points: &[Point]) -> Vec<f64> {
    let gap = |i: usize| ((points[i].0 - points[i - 1].0) / 1000.0).clamp(0.0, MAX_GAP_S);
    (0..points.len())
        .map(|i| match i {
            0 if points.len() > 1 => gap(1),
            0 => 1.0,
            _ => gap(i),
        })
        .collect()
}

/// Seconds of data in `points`.
pub fn span_s(points: &[Point]) -> f64 {
    weights(points).iter().sum()
}

/// Share of the time strictly above `threshold`, in [0, 1].
pub fn share_above(points: &[Point], threshold: f64) -> Option<f64> {
    let w = weights(points);
    let total: f64 = w.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let above: f64 = points.iter().zip(&w).filter(|((_, v), _)| *v > threshold).map(|(_, w)| w).sum();
    Some(above / total)
}

/// Time-weighted mean.
pub fn mean(points: &[Point]) -> Option<f64> {
    let w = weights(points);
    let total: f64 = w.iter().sum();
    if total <= 0.0 {
        return None;
    }
    Some(points.iter().zip(&w).map(|((_, v), w)| v * w).sum::<f64>() / total)
}

/// Nearest-rank percentile of the values (not time-weighted).
pub fn percentile(points: &[Point], p: f64) -> Option<f64> {
    let values: Vec<f64> = points.iter().map(|(_, v)| *v).collect();
    crate::stats::percentile(&values, p)
}

/// Median value.
pub fn median(points: &[Point]) -> Option<f64> {
    percentile(points, 50.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` points one second apart, starting at `t0_s`.
    fn series(t0_s: f64, values: &[f64]) -> Vec<Point> {
        values.iter().enumerate().map(|(i, v)| ((t0_s + i as f64) * 1000.0, *v)).collect()
    }

    #[test]
    fn window_keeps_the_last_seconds() {
        let pts = series(0.0, &[1.0; 100]);
        let w = window(&pts, 60);
        assert_eq!(w.len(), 60);
        assert_eq!(w[0].0, 40_000.0);
        assert!(window(&[], 60).is_empty());
        assert_eq!(window(&[(0.0, f64::NAN), (1.0, 2.0)], 60), vec![(1.0, 2.0)]);
    }

    #[test]
    fn spans_and_gaps() {
        assert_eq!(span_s(&series(0.0, &[0.0; 10])), 10.0);
        assert_eq!(span_s(&[(0.0, 1.0)]), 1.0);
        assert_eq!(span_s(&[]), 0.0);
        // A 30 s pause counts as at most MAX_GAP_S.
        let paused = [(0.0, 1.0), (1000.0, 1.0), (31_000.0, 1.0)];
        assert_eq!(span_s(&paused), 1.0 + 1.0 + MAX_GAP_S);
    }

    #[test]
    fn mixed_rates_are_weighted_by_time() {
        // 10 s of 1 Hz history at 0 %, then 10 s of 2 Hz scan samples at 100 %.
        let mut pts = series(0.0, &[0.0; 10]);
        pts.extend((1..=20).map(|i| ((9.0 + f64::from(i) * 0.5) * 1000.0, 100.0)));
        let share = share_above(&pts, 50.0).unwrap();
        assert!((share - 0.5).abs() < 1e-9, "{share}");
        assert!((mean(&pts).unwrap() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn spike_versus_sustained() {
        let mut spike = vec![10.0; 51];
        spike.extend([100.0; 9]);
        assert!(share_above(&series(0.0, &spike), 85.0).unwrap() < 0.6);
        assert_eq!(share_above(&series(0.0, &[95.0; 60]), 85.0), Some(1.0));
        assert_eq!(share_above(&[], 85.0), None);
    }

    #[test]
    fn percentiles() {
        let pts = series(0.0, &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(median(&pts), Some(2.0));
        assert_eq!(percentile(&pts, 100.0), Some(4.0));
    }
}
