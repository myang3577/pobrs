//! The seeded random generator of the simulations. The same seed gives the same items.

/// A `SplitMix64` generator.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// Creates a generator that repeats the same sequence for the same `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 up to, but not including, 1.
    #[expect(
        clippy::cast_precision_loss,
        reason = "53 bits fit the fraction of an f64."
    )]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// An index below `len`, or 0 when `len` is 0.
    pub fn below(&mut self, len: usize) -> usize {
        let wide = u128::from(self.next_u64()) * u128::try_from(len).unwrap_or(0);
        usize::try_from(wide >> 64).unwrap_or(0)
    }

    /// The index of a weight, in proportion to the weights. `None` when no weight is positive.
    pub fn pick(&mut self, weights: impl Iterator<Item = f64> + Clone) -> Option<usize> {
        let total: f64 = weights.clone().sum();
        if total <= 0.0 {
            return None;
        }
        let mut left = self.unit() * total;
        let mut last = None;
        for (index, weight) in weights.enumerate().filter(|(_, weight)| *weight > 0.0) {
            last = Some(index);
            if left < weight {
                break;
            }
            left -= weight;
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    #[test]
    fn picks_in_proportion_to_the_weights() {
        let mut rng = Rng::new(7);
        let mut hits = [0_u32; 3];
        for _ in 0..40_000 {
            if let Some(index) = rng.pick([1.0, 0.0, 3.0].into_iter()) {
                hits[index] += 1;
            }
        }
        assert_eq!(hits[1], 0);
        assert!((9_600..10_400).contains(&hits[0]), "{hits:?}");
        assert_eq!(rng.pick([0.0].into_iter()), None);
        assert!((0..100).all(|_| rng.below(3) < 3));
    }
}
