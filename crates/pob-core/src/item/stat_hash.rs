//! The trade stat hash of a list of stat IDs (`HashStats` with `murmurHash2`).

/// Seed of the hash of one stat ID.
const STAT_SEED: u32 = 0xC58F_1A7B;
/// Seed of the trade hash of the stat hashes.
const TRADE_SEED: u32 = 0x0231_2233;
const MIX: u32 = 0x5BD1_E995;

/// 32-bit `MurmurHash2` of `key`.
#[must_use]
pub fn murmur_hash2(key: &[u8], seed: u32) -> u32 {
    let mut hash = seed ^ u32::try_from(key.len()).unwrap_or(u32::MAX);
    let (blocks, tail) = key.as_chunks::<4>();
    for block in blocks {
        let mut k = u32::from_le_bytes(*block);
        k = k.wrapping_mul(MIX);
        k ^= k >> 24;
        k = k.wrapping_mul(MIX);
        hash = hash.wrapping_mul(MIX) ^ k;
    }
    if !tail.is_empty() {
        let mut bytes = [0; 4];
        bytes[..tail.len()].copy_from_slice(tail);
        hash = (hash ^ u32::from_le_bytes(bytes)).wrapping_mul(MIX);
    }
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(MIX);
    hash ^ (hash >> 15)
}

/// The trade hash of the stat IDs `stats`: the hash of the hashes of the IDs.
#[must_use]
pub fn hash_stats<S: AsRef<str>>(stats: &[S]) -> u32 {
    let hashes: Vec<u8> = stats
        .iter()
        .flat_map(|stat| murmur_hash2(stat.as_ref().as_bytes(), STAT_SEED).to_le_bytes())
        .collect();
    murmur_hash2(&hashes, TRADE_SEED)
}

/// The trade hash of pre-computed 32-bit stat hashes (such as `Stats.Hash` in `PoE` 2).
#[must_use]
pub fn hash_stat_hashes(stat_hashes: &[u32]) -> u32 {
    let bytes: Vec<u8> = stat_hashes
        .iter()
        .flat_map(|hash| hash.to_le_bytes())
        .collect();
    murmur_hash2(&bytes, TRADE_SEED)
}

#[cfg(test)]
mod tests {
    use super::{hash_stat_hashes, hash_stats, murmur_hash2};

    #[test]
    fn hashes_stats_as_the_trade_site() {
        // The trade stats of fire resistance and strength.
        assert_eq!(
            hash_stats(&["base_fire_damage_resistance_%"]),
            3_372_524_247
        );
        assert_eq!(hash_stats(&["additional_strength"]), 4_080_418_644);
        assert_eq!(
            hash_stat_hashes(&[murmur_hash2(b"additional_strength", 0xC58F_1A7B)]),
            4_080_418_644
        );
    }
}
