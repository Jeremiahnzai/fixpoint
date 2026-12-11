//! Window statistics used by the rules (spec §6.1). Non-finite values are ignored.

/// Exponentially weighted moving average, oldest to newest. `alpha` in (0, 1].
pub fn ewma(values: &[f64], alpha: f64) -> Option<f64> {
    let alpha = alpha.clamp(f64::MIN_POSITIVE, 1.0);
    values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(None, |acc, v| Some(acc.map_or(v, |a| alpha * v + (1.0 - alpha) * a)))
}

/// Nearest-rank percentile, `p` in [0, 100].
pub fn percentile(values: &[f64], p: f64) -> Option<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let p = p.clamp(0.0, 100.0);
    let rank = ((p / 100.0) * v.len() as f64).ceil() as usize;
    v.get(rank.saturating_sub(1)).copied()
}

/// Share of samples strictly above `threshold`, in [0, 1]. A spike is not "sustained".
pub fn sustained_ratio(values: &[f64], threshold: f64) -> Option<f64> {
    let finite: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if finite.is_empty() {
        return None;
    }
    let above = finite.iter().filter(|v| **v > threshold).count();
    Some(above as f64 / finite.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ewma_cases() {
        assert_eq!(ewma(&[], 0.3), None);
        assert_eq!(ewma(&[50.0], 0.3), Some(50.0));
        let v = ewma(&[0.0, 100.0], 0.5).unwrap();
        assert!((v - 50.0).abs() < 1e-9);
        assert_eq!(ewma(&[10.0, f64::NAN, 10.0], 0.5), Some(10.0));
    }

    #[test]
    fn percentile_table() {
        let data: Vec<f64> = (1..=100).map(f64::from).collect();
        for (p, want) in [(0.0, 1.0), (50.0, 50.0), (95.0, 95.0), (100.0, 100.0)] {
            assert_eq!(percentile(&data, p), Some(want), "p{p}");
        }
        assert_eq!(percentile(&[], 50.0), None);
        assert_eq!(percentile(&[f64::NAN], 50.0), None);
    }

    #[test]
    fn a_short_spike_is_not_sustained() {
        // 60 one-second samples: 8 s at 100 %, the rest at 10 %.
        let mut window = vec![10.0; 52];
        window.extend([100.0; 8]);
        let r = sustained_ratio(&window, 85.0).unwrap();
        assert!(r < 0.6, "{r}");
    }

    #[test]
    fn a_long_load_is_sustained() {
        let mut window = vec![95.0; 50];
        window.extend([20.0; 10]);
        assert!(sustained_ratio(&window, 85.0).unwrap() >= 0.6);
        assert_eq!(sustained_ratio(&[], 85.0), None);
    }
}
