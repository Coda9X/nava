/// Applies gain with a smooth soft-knee limiter (tanh) so loud speech does not harsh-clip
/// or distort even at elevated gain settings.
pub fn apply_gain_soft_clip(samples: &mut [f32], gain: f32) {
    let safe_gain = if gain.is_finite() {
        gain.clamp(0.5, 3.0)
    } else {
        1.0
    };
    if (safe_gain - 1.0).abs() < 0.001 && samples.iter().all(|s| s.abs() <= 0.92) {
        return;
    }
    const KNEE: f32 = 0.72;
    const SPAN: f32 = 0.28;
    for sample in samples.iter_mut() {
        let boosted = *sample * safe_gain;
        let abs = boosted.abs();
        *sample = if abs <= KNEE {
            boosted
        } else {
            let excess = (abs - KNEE) / SPAN;
            (KNEE + SPAN * excess.tanh()).copysign(boosted)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_clips_gain_within_bounds() {
        let mut unity = vec![-0.5, 0.0, 0.5];
        apply_gain_soft_clip(&mut unity, 1.0);
        assert_eq!(unity, vec![-0.5, 0.0, 0.5]);

        let mut hot = vec![-0.9, -0.4, 0.4, 0.9];
        apply_gain_soft_clip(&mut hot, 3.0);
        for s in hot {
            assert!(s >= -1.0 && s <= 1.0);
        }
    }
}
