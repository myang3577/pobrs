//! The random number generator of the game client: `TinyMT32` with the parameters of RFC 8682.
//! The client mixes the state words in another order than the reference implementation.

const MAT1: u32 = 0x8F70_11EE;
const MAT2: u32 = 0xFC78_FF1F;
const TMAT: u32 = 0x3793_FDFF;

/// A `TinyMT32` generator.
#[derive(Debug, Clone)]
pub struct TinyMt32([u32; 4]);

/// One round of the reference `tinymt32_init_by_array` at `index`. `key` is the key of the
/// round. Returns the next index.
fn mix_key(state: &mut [u32; 4], index: u32, key: u32) -> u32 {
    let [at, next, after, before] = slots(index);
    let value = state[at] ^ state[next] ^ state[before];
    let round = (value ^ (value >> 27)).wrapping_mul(0x0019_660D);
    state[next] = state[next].wrapping_add(round);
    let round = round.wrapping_add(key).wrapping_add(index);
    state[after] = state[after].wrapping_add(round);
    state[at] = round;
    (index + 1) % 4
}

/// One of the last rounds of the reference `tinymt32_init_by_array`, without a key.
fn mix_last(state: &mut [u32; 4], index: u32) -> u32 {
    let [at, next, after, before] = slots(index);
    let value = state[at]
        .wrapping_add(state[next])
        .wrapping_add(state[before]);
    let round = (value ^ (value >> 27)).wrapping_mul(0x5D58_8B65);
    state[next] ^= round;
    let round = round.wrapping_sub(index);
    state[after] ^= round;
    state[at] = round;
    (index + 1) % 4
}

/// The four state words from `index` on.
fn slots(index: u32) -> [usize; 4] {
    [0, 1, 2, 3].map(|offset| ((index + offset) % 4) as usize)
}

impl TinyMt32 {
    /// The generator of several keys (`tinymt32_init_by_array`). It reads at most 7 keys.
    #[must_use]
    pub fn from_keys(keys: &[u32]) -> Self {
        let count = u32::try_from(keys.len()).unwrap_or(u32::MAX);
        let mut state = [0, MAT1, MAT2, TMAT];
        // The first round mixes the number of keys.
        let mut index = mix_key(&mut state, 0, count);
        for round in 0..7 {
            index = mix_key(&mut state, index, keys.get(round).copied().unwrap_or(0));
        }
        for _ in 0..4 {
            index = mix_last(&mut state, index);
        }
        Self(state).warmed_up()
    }

    /// The generator of one seed (`tinymt32_init`).
    #[must_use]
    pub fn from_seed(seed: u32) -> Self {
        let mut state = [seed, MAT1, MAT2, TMAT];
        for round in 1..8_u32 {
            let current = (round % 4) as usize;
            let previous = ((round - 1) % 4) as usize;
            let mixed = state[previous] ^ (state[previous] >> 30);
            state[current] ^= round.wrapping_add(0x6C07_8965_u32.wrapping_mul(mixed));
        }
        Self(state).warmed_up()
    }

    fn warmed_up(mut self) -> Self {
        for _ in 0..8 {
            self.next_state();
        }
        self
    }

    fn next_state(&mut self) {
        let s = &mut self.0;
        let mut a = s[3];
        let mut b = (s[0] & 0x7FFF_FFFF) ^ s[1] ^ s[2];
        a ^= a << 1;
        b ^= (b >> 1) ^ a;
        let mask = 0_u32.wrapping_sub(b & 1);
        s[0] = s[1];
        s[1] = s[2] ^ (mask & MAT1);
        s[2] = a ^ (b << 10) ^ (mask & MAT2);
        s[3] = b;
    }

    fn next_u32(&mut self) -> u32 {
        self.next_state();
        let s = &self.0;
        let b = s[0].wrapping_add(s[2] >> 8);
        let a = s[3] ^ b;
        if b & 1 == 0 { a } else { a ^ TMAT }
    }

    /// A value below `bound`, without modulo bias. `bound` 0 and 1 give 0 and roll nothing.
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        // Rolls in the incomplete range at the top of `u32` are rolled again.
        let limit = (1_u64 << 32) / u64::from(bound) * u64::from(bound);
        loop {
            let value = self.next_u32();
            if u64::from(value) < limit {
                return value % bound;
            }
        }
    }

    /// A value from `min` to `max`, both included.
    pub fn between(&mut self, min: u32, max: u32) -> u32 {
        // The client shifts both ends by 2^31 and shifts the roll back.
        let low = min.wrapping_add(0x8000_0000);
        let high = max.wrapping_add(0x8000_0000);
        let roll = self.below(high.wrapping_sub(low).wrapping_add(1));
        roll.wrapping_add(low).wrapping_add(0x8000_0000)
    }
}

#[cfg(test)]
mod tests {
    use super::TinyMt32;

    #[test]
    fn between_covers_both_ends() {
        let mut rng = TinyMt32::from_keys(&[1, 2]);
        let rolls: Vec<u32> = (0..2000).map(|_| rng.between(0, 3)).collect();
        assert!(rolls.iter().all(|roll| *roll <= 3));
        for value in 0..=3 {
            assert!(rolls.contains(&value), "{value} is never rolled");
        }
        assert_eq!(rng.between(5, 5), 5);
    }

    /// Values of this port, which reproduces the upstream tables. A change of the generator
    /// changes them.
    #[test]
    fn the_generator_gives_the_client_values() {
        let mut passive = TinyMt32::from_keys(&[36634, 1234]);
        let rolls: Vec<u32> = (0..4).map(|_| passive.below(1000)).collect();
        assert_eq!(rolls, [218, 200, 766, 922]);
        assert_eq!(passive.between(0, 100), 52);
        let mut single = TinyMt32::from_seed(100);
        let rolls: Vec<u32> = (0..4).map(|_| single.below(1000)).collect();
        assert_eq!(rolls, [714, 941, 97, 376]);
    }

    #[test]
    fn each_key_changes_the_rolls() {
        let roll = |keys: &[u32]| TinyMt32::from_keys(keys).below(1 << 30);
        assert_ne!(roll(&[36634, 1234]), roll(&[36634, 1235]));
        assert_ne!(roll(&[36634, 1234]), roll(&[36634, 1234, 0]));
    }
}
