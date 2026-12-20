//! The random number generators of the game client that decide the conquest of a passive (port of
//! `Source/Random/` of `TimelessJewelData`). Both are a `TinyMT32` variant.

const MAT1: u32 = 0x8F70_11EE;
const MAT2: u32 = 0xFC78_FF1F;
const TMAT: u32 = 0x3793_FDFF;

/// The state of a `TinyMT32` generator: a step counter and four state words.
#[derive(Clone)]
struct State([u32; 5]);

impl State {
    fn next_state(&mut self) {
        let s = &mut self.0;
        let mut a = s[4];
        let mut b = (s[1] & 0x7FFF_FFFF) ^ s[2] ^ s[3];
        a ^= a << 1;
        b ^= (b >> 1) ^ a;
        s[1] = s[2];
        s[2] = s[3];
        s[3] = a ^ (b << 10);
        s[4] = b;
        let mask = 0_u32.wrapping_sub(b & 1);
        s[2] ^= mask & MAT1;
        s[3] ^= mask & MAT2;
        s[0] = s[0].wrapping_add(1);
    }

    fn next_u32(&mut self) -> u32 {
        self.next_state();
        let s = &self.0;
        let b = s[1].wrapping_add(s[3] >> 8);
        let a = s[4] ^ b;
        if b & 1 == 0 { a } else { a ^ TMAT }
    }

    /// A value below `bound`, without modulo bias. `bound` 0 and 1 give 0.
    fn below(&mut self, bound: u32) -> u32 {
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
}

/// The generator of the conquest of one passive: two seeds, the passive id (or the jewel socket
/// id) and the jewel seed (`RandomNumberGenerator.cs`).
#[derive(Clone)]
pub(super) struct PassiveRng(State);

/// Mixes the state words at `index` (the `Initialize` rounds of the client).
fn mix(state: &mut [u32; 5], index: u32, sum: bool, add: u32) -> u32 {
    let slot = |offset: u32| ((index + offset) % 4 + 1) as usize;
    let (at, next, after, before) = (slot(0), slot(1), slot(2), slot(3));
    let round = if sum {
        let value = state[at]
            .wrapping_add(state[next])
            .wrapping_add(state[before]);
        (value ^ (value >> 27)).wrapping_mul(0x5D58_8B65)
    } else {
        let value = state[at] ^ state[next] ^ state[before];
        (value ^ (value >> 27)).wrapping_mul(0x0019_660D)
    };
    if sum {
        state[next] ^= round;
        let round = round.wrapping_sub(index);
        state[after] ^= round;
        state[at] = round;
    } else {
        state[next] = state[next].wrapping_add(round);
        let round = round.wrapping_add(add).wrapping_add(index);
        state[after] = state[after].wrapping_add(round);
        state[at] = round;
    }
    (index + 1) % 4
}

impl PassiveRng {
    pub(super) fn new(seed0: u32, seed1: u32) -> Self {
        let mut state = [0, 0x4033_6050, 0xCFA3_723C, 0x3CAC_5F6F, 0x3793_FDFF];
        let mut index = 1;
        for seed in [seed0, seed1] {
            index = mix(&mut state, index, false, seed);
        }
        for _ in 0..5 {
            index = mix(&mut state, index, false, 0);
        }
        for _ in 0..4 {
            index = mix(&mut state, index, true, 0);
        }
        let mut state = State(state);
        for _ in 0..8 {
            state.next_state();
        }
        Self(state)
    }

    /// A value below `bound` (`Generate(exclusiveMaximumValue)`).
    pub(super) fn below(&mut self, bound: u32) -> u32 {
        self.0.below(bound)
    }

    /// A value from `min` to `max`, both included (`Generate(minimumValue, maximumValue)`).
    pub(super) fn between(&mut self, min: u32, max: u32) -> u32 {
        // The client shifts both ends by 2^31 and shifts the roll back.
        let low = min.wrapping_add(0x8000_0000);
        let high = max.wrapping_add(0x8000_0000);
        let roll = self.below(high.wrapping_sub(low).wrapping_add(1));
        roll.wrapping_add(low).wrapping_add(0x8000_0000)
    }
}

/// The generator of the ascendancy walk of Zorath: one seed, the jewel seed
/// (`SingleSeedRandomNumberGenerator.cs`).
pub(super) struct SingleSeedRng(State);

impl SingleSeedRng {
    pub(super) fn new(seed: u32) -> Self {
        let mut state = [0, seed, MAT1, MAT2, TMAT];
        for i in 1..8_u32 {
            let current = ((i & 3) + 1) as usize;
            let previous = (((i - 1) & 3) + 1) as usize;
            let mixed = state[previous] ^ (state[previous] >> 30);
            state[current] ^= i.wrapping_add(0x6C07_8965_u32.wrapping_mul(mixed));
        }
        let mut state = State(state);
        for _ in 0..8 {
            state.next_state();
        }
        Self(state)
    }

    /// A value below `bound`.
    pub(super) fn below(&mut self, bound: u32) -> u32 {
        self.0.below(bound)
    }
}

#[cfg(test)]
mod tests {
    use super::{PassiveRng, SingleSeedRng};

    #[test]
    fn between_covers_both_ends() {
        let mut rng = PassiveRng::new(1, 2);
        let rolls: Vec<u32> = (0..2000).map(|_| rng.between(0, 3)).collect();
        assert!(rolls.iter().all(|roll| *roll <= 3));
        for value in 0..=3 {
            assert!(rolls.contains(&value), "{value} is never rolled");
        }
        assert_eq!(rng.between(5, 5), 5);
    }

    /// Values of this port, which reproduces the upstream tables. A change of the generators
    /// changes them.
    #[test]
    fn the_generators_give_the_client_values() {
        let mut passive = PassiveRng::new(36634, 1234);
        let rolls: Vec<u32> = (0..4).map(|_| passive.below(1000)).collect();
        assert_eq!(rolls, [218, 200, 766, 922]);
        assert_eq!(passive.between(0, 100), 52);
        let mut single = SingleSeedRng::new(100);
        let rolls: Vec<u32> = (0..4).map(|_| single.below(1000)).collect();
        assert_eq!(rolls, [714, 941, 97, 376]);
    }

    #[test]
    fn the_generators_repeat_for_the_same_seeds() {
        let roll = |seed| {
            let mut rng = PassiveRng::new(36634, seed);
            (rng.below(100), rng.below(1000))
        };
        assert_eq!(roll(1234), roll(1234));
        assert_ne!(roll(1234), roll(1235));
        let mut first = SingleSeedRng::new(100);
        let mut second = SingleSeedRng::new(100);
        assert_eq!(first.below(7), second.below(7));
    }
}
