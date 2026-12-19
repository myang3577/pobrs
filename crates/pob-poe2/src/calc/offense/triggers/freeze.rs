//! Sustained rate of Freezes.

use std::collections::VecDeque;

/// Tolerance of counts and times that should be whole numbers.
const EPSILON: f64 = 1e-9;

/// Freezes before the measurement. Fewer threshold penalties stack on them.
const SKIPPED_FREEZES: u32 = 32;

/// Freezes of the measurement.
const MEASURED_FREEZES: u32 = 32;

/// The penalty that each Freeze adds to the Freeze threshold of the enemy.
#[derive(Debug, Clone, Copy)]
pub(super) struct FreezePenalty {
    /// Penalty as a fraction of the threshold (`FreezeThresholdModifier`).
    pub threshold: f64,
    /// Duration in seconds (`FreezeModifierDuration`).
    pub duration: f64,
}

/// Sustained Freezes per second from evenly spaced hits with `buildup` percent each. A frozen
/// enemy gains no buildup. Each Freeze resets the buildup and adds a penalty, which divides the
/// buildup by 1 plus the sum of the active penalties.
pub(super) fn freeze_rate(
    hit_rate: f64,
    buildup: f64,
    frozen_time: f64,
    penalty: FreezePenalty,
) -> f64 {
    let mut expiries: VecDeque<f64> = VecDeque::new();
    let (mut hit, mut measure_start) = (0.0_f64, 0.0);
    for freeze in 0..SKIPPED_FREEZES + MEASURED_FREEZES {
        if freeze == SKIPPED_FREEZES {
            measure_start = hit;
        }
        expiries.push_back(hit / hit_rate + penalty.duration);
        hit += (frozen_time * hit_rate - EPSILON).ceil().max(1.0);
        let mut total = 0.0;
        loop {
            while expiries
                .front()
                .is_some_and(|expiry| expiry * hit_rate <= hit + EPSILON)
            {
                expiries.pop_front();
            }
            let active = u32::try_from(expiries.len()).map_or(0.0, f64::from);
            let per_hit = buildup / (1.0 + penalty.threshold * active);
            let needed = ((100.0 - total) / per_hit - EPSILON).ceil();
            // Hits before the next penalty expires all use the same threshold.
            let available = expiries.front().map_or(f64::INFINITY, |expiry| {
                (expiry * hit_rate - hit - EPSILON).ceil()
            });
            if needed <= available {
                hit += needed - 1.0;
                break;
            }
            total += available * per_hit;
            hit += available;
        }
    }
    f64::from(MEASURED_FREEZES) * hit_rate / (hit - measure_start)
}

#[cfg(test)]
mod tests {
    use super::{FreezePenalty, freeze_rate};

    const PENALTY: FreezePenalty = FreezePenalty {
        threshold: 5.0,
        duration: 14.0,
    };

    #[test]
    fn hits_that_always_freeze_only_wait_for_the_freeze_to_end() {
        // Every hit freezes despite the penalties, and the enemy is frozen for 4 of the hits.
        let rate = freeze_rate(1.0, 1e6, 4.0, PENALTY);
        assert!((rate - 0.25).abs() < 1e-9, "{rate}");
    }

    #[test]
    fn small_buildup_waits_for_the_penalty_to_expire() {
        let strong = freeze_rate(2.0, 50.0, 4.0, PENALTY);
        let weak = freeze_rate(2.0, 5.0, 4.0, PENALTY);
        assert!(weak < strong, "weak {weak} strong {strong}");
        assert!(strong < 0.25, "{strong}");
    }
}
