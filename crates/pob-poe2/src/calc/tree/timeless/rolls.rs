//! What the client rolls for the notables that a timeless jewel conquers
//! (`Modules/TimelessJewel.lua`).

use std::collections::BTreeMap;

use pob_data_gen::game_data::{OverrideInput, TinyMt32};

/// A constant of the client in the seed of each conquest.
const CONQUEST_KEY: u32 = 12_345;

/// The hidden value that the game gives a jewel in a socket
/// (`local_unique_jewel_break_timeless_jewel_calculators`). `version` is the jewel type and `slot`
/// the `PassiveJewelSlots` row of the socket, so the same seed differs for each socket.
pub(super) fn break_value(seed: u32, version: u8, slot: u32) -> i16 {
    // The 1 and the 0 come from values of the game. Their meaning is unknown.
    let mut rng = TinyMt32::from_keys(&[seed, u32::from(version), 1, slot, 0]);
    let roll = rng.below(1 << 16);
    i16::try_from(i64::from(roll) - (1 << 15)).unwrap_or_default()
}

fn break_key(break_value: i16) -> u32 {
    u32::from(break_value.cast_unsigned())
}

/// The entry of `pool` that replaces the notable `node`. Each entry has its spawn weight.
pub(super) fn conquer_notable<T: Copy>(
    node: u32,
    break_value: i16,
    pool: &[(u32, T)],
) -> Option<T> {
    let mut rng = TinyMt32::from_keys(&[node, break_key(break_value), CONQUEST_KEY]);
    // Whether the jewel replaces the notable. Both jewels have a chance of 100%.
    rng.below(101);
    let mut total = 0;
    let mut pick = None;
    for &(weight, entry) in pool {
        total += weight;
        if rng.below(total) < weight {
            pick = Some(entry);
        }
    }
    pick
}

/// The sum of the values of the candidates, which seeds the roll of the overrides. The conditions
/// only mix the sum. They have no known meaning.
fn override_sum(
    (candidates, inputs): (&[u32], &BTreeMap<u32, OverrideInput>),
    (socket, version): (u32, u8),
    first_hash: u32,
) -> u32 {
    let mut sum = first_hash;
    for (size, node) in (1_u32..).zip(candidates) {
        let Some(input) = inputs.get(node) else {
            continue;
        };
        sum = sum.wrapping_add_signed(input.stat3);
        if node.is_multiple_of(2) {
            sum = sum.wrapping_add(input.stat_count);
        }
        if node.is_multiple_of(3) {
            sum = sum.wrapping_add(node / 1000);
        }
        if (input.stat_count + node) % 5 < 2 {
            sum = sum.wrapping_add(socket % 47 + u32::from(version));
        }
        // A remainder of C is not positive for a negative sum.
        if (i64::from(*node) + i64::from(input.stat5)) % 7 > 5 {
            sum = sum.wrapping_add(size).wrapping_add_signed(input.stat2);
        }
    }
    sum
}

/// The passives that the overrides land on, each with the position of its override in `hashes`.
/// `hashes` holds the passive ids of the overrides in the order of their lines. Only the first two
/// land. `candidates` holds the notables in the radius in the order of the client.
pub(super) fn place_overrides(
    (candidates, inputs): (&[u32], &BTreeMap<u32, OverrideInput>),
    (socket, version): (u32, u8),
    hashes: &[u32],
    break_value: i16,
) -> Vec<(u32, usize)> {
    let (Some(&nearest), Some(&farthest), Some(&first_hash)) =
        (candidates.first(), candidates.last(), hashes.first())
    else {
        return Vec::new();
    };
    let count = u32::try_from(candidates.len()).unwrap_or(u32::MAX);
    let sum = override_sum((candidates, inputs), (socket, version), first_hash);
    let last_key = if nearest.is_multiple_of(2) {
        socket
    } else {
        farthest
    };
    let mut rng = TinyMt32::from_keys(&[sum, break_key(break_value), last_key]);
    let first = rng.below(count);
    let mut placed = vec![first];
    // The client does not roll the second one. It lands some candidates after the first.
    if let Some(hash) = hashes.get(1)
        && count > 1
    {
        let offset = if count == 2 {
            1
        } else {
            hash.wrapping_add(sum) % (count - 2) + 1
        };
        placed.push((first + offset) % count);
    }
    placed
        .into_iter()
        .enumerate()
        .filter_map(|(index, position)| Some((*candidates.get(position as usize)?, index)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{break_value, conquer_notable};

    const HEROIC_TRAGEDY: u8 = 6;
    const UNDYING_HATE: u8 = 7;

    /// The values of jewels in the game: seed, slot of the socket, value.
    #[test]
    fn the_hidden_value_of_a_socket_is_the_value_of_the_game() {
        for (slot, value) in [
            (0, 12_545),
            (4, 32_675),
            (5, -21_986),
            (11, -7487),
            (13, -32_132),
            (18, 3179),
        ] {
            assert_eq!(
                break_value(5998, HEROIC_TRAGEDY, slot),
                value,
                "slot {slot}"
            );
        }
        for (seed, slot, value) in [
            (20_173, 4, 29_315),
            (15_242, 4, 9986),
            (27_832, 4, -11_101),
            (7717, 5, 29_476),
            (15_340, 12, -6661),
            (15_340, 17, 2660),
            (15_340, 20, 20_852),
        ] {
            assert_eq!(break_value(seed, UNDYING_HATE, slot), value, "seed {seed}");
        }
    }

    #[test]
    fn a_heavier_notable_lands_more_often() {
        let pool = [(1000, 'a'), (250, 'b')];
        let picks: Vec<char> = (0..2000)
            .filter_map(|value| conquer_notable(61_104, value, &pool))
            .collect();
        assert_eq!(picks.len(), 2000);
        let light = picks.iter().filter(|pick| **pick == 'b').count();
        assert!((300..500).contains(&light), "{light} of 2000");
        assert_eq!(conquer_notable::<char>(61_104, 0, &[]), None);
    }
}
