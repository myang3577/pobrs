//! Per-parser sharded cache of parse results (`parseModCache` upstream).

use std::array;
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use super::ParseResult;

/// Number of independent lock shards in each parser's cache (power of two).
const SHARDS: usize = 64;
const _: () = assert!(SHARDS.is_power_of_two());

type Shard = RwLock<HashMap<Box<str>, Arc<ParseResult>>>;

/// Sharded concurrent cache owned by one [`super::ModParser`].
pub(super) struct ParseCache {
    shards: [Shard; SHARDS],
}

impl ParseCache {
    pub(super) fn new() -> Self {
        Self {
            shards: array::from_fn(|_| RwLock::default()),
        }
    }

    /// Returns the cached parse result of `line`, calling `parse` outside the lock on a miss.
    pub(super) fn get_or_parse(
        &self,
        line: &str,
        parse: impl FnOnce(&str) -> ParseResult,
    ) -> Arc<ParseResult> {
        let shard = &self.shards[shard_index(line)];
        if let Some(cached) = shard
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(line)
            .cloned()
        {
            return cached;
        }
        // Parse outside the shard write lock so slow parses do not block other lines in this shard.
        let parsed = Arc::new(parse(line));
        let mut write = shard.write().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(write.entry(line.into()).or_insert(parsed))
    }
}

/// Fast non-cryptographic FNV-1a hash used only to pick a shard index.
fn shard_index(line: &str) -> usize {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in line.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    usize::try_from(hash & u64::try_from(SHARDS - 1).unwrap_or(0)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};
    use std::thread;

    use crate::mod_parser::shipped_parser;

    #[test]
    fn repeated_lines_share_one_result() -> Result<(), String> {
        let parser = shipped_parser()?;
        let first = parser.parse_shared("+17% to Fire Resistance");
        let second = parser.parse_shared("+17% to Fire Resistance");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(*first, parser.parse_uncached("+17% to Fire Resistance"));
        Ok(())
    }

    #[test]
    fn different_lines_keep_their_own_results() -> Result<(), String> {
        let parser = shipped_parser()?;
        let fire = parser.parse_shared("+11% to Fire Resistance");
        let cold = parser.parse_shared("+11% to Cold Resistance");
        assert_ne!(fire.mods, cold.mods);
        Ok(())
    }

    #[test]
    fn differently_cased_lines_parse_equal() -> Result<(), String> {
        // The parser lower-cases and squashes the line itself, so equal results stay correct.
        let parser = shipped_parser()?;
        let plain = parser.parse_shared("+13% to Fire Resistance");
        let spaced = parser.parse_shared("+13%  to  fire resistance");
        assert_eq!(plain.mods, spaced.mods);
        Ok(())
    }

    #[test]
    fn recursive_presence_line_does_not_reenter_borrows() -> Result<(), String> {
        let parser = shipped_parser()?;
        let line = "You and Allies in your Presence have +10% to Fire Resistance";
        let result = parser.parse_shared(line);
        assert_eq!(*result, parser.parse_uncached(line));
        Ok(())
    }

    #[test]
    fn cold_concurrent_threads_share_one_cached_arc() -> Result<(), String> {
        let parser = shipped_parser()?;
        let line = "+29% to Chaos Resistance";
        let barrier = Arc::new(Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let parser = parser.clone();
                thread::spawn(move || {
                    barrier.wait();
                    parser.parse_shared(line)
                })
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect();
        assert_eq!(results.len(), 8);
        for result in &results[1..] {
            assert!(Arc::ptr_eq(&results[0], result));
        }
        Ok(())
    }
}
