//! Process-wide cache of parse results (`parseModCache` upstream).
//!
//! Uses a bounded thread-local L1 cache backed by a sharded global `RwLock` table so parallel
//! evaluation workers (node power, anoint ranking, unique ranking) avoid reader-lock cache-line
//! contention on repeated modifier lines.

use std::array;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use super::{ParseResult, parse_uncached};

/// Number of independent lock shards in the process-wide cache (power of two).
const SHARDS: usize = 64;
const _: () = assert!(SHARDS.is_power_of_two());

/// Maximum entries retained in a thread's L1 cache so per-thread L1 memory stays bounded.
const LOCAL_CACHE_LIMIT: usize = 4_096;

type Shard = RwLock<HashMap<Box<str>, Arc<ParseResult>>>;

/// Results by raw line text, sharded to avoid single-lock contention across worker threads.
static CACHE: LazyLock<[Shard; SHARDS]> = LazyLock::new(|| array::from_fn(|_| RwLock::default()));

thread_local! {
    /// Per-thread L1 mirror of `Arc<ParseResult>` handles from `CACHE` (no shard lock on hits).
    static LOCAL_CACHE: RefCell<HashMap<Box<str>, Arc<ParseResult>>> =
        RefCell::new(HashMap::new());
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

fn store_local(line: &str, result: &Arc<ParseResult>) {
    LOCAL_CACHE.with(|cell| {
        let mut local = cell.borrow_mut();
        if local.len() >= LOCAL_CACHE_LIMIT {
            local.clear();
        }
        local.insert(line.into(), Arc::clone(result));
    });
}

/// Returns the parse result of `line`. A line that an earlier call parsed is not parsed again.
#[must_use]
pub fn parse_shared(line: &str) -> Arc<ParseResult> {
    if let Some(hit) = LOCAL_CACHE.with(|cell| cell.borrow().get(line).cloned()) {
        return hit;
    }

    let shard = &CACHE[shard_index(line)];
    let cached = shard
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(line)
        .cloned();
    if let Some(result) = cached {
        store_local(line, &result);
        return result;
    }

    // Parse outside the shard write lock so slow parses do not block other lines in this shard.
    let parsed = Arc::new(parse_uncached(line));
    let entry = {
        let mut write = shard.write().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(write.entry(line.into()).or_insert(parsed))
    };
    store_local(line, &entry);
    entry
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::thread;

    use super::*;

    #[test]
    fn repeated_lines_share_one_result() {
        let first = parse_shared("+17% to Fire Resistance");
        let second = parse_shared("+17% to Fire Resistance");
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(*first, parse_uncached("+17% to Fire Resistance"));
    }

    #[test]
    fn different_lines_keep_their_own_results() {
        let fire = parse_shared("+11% to Fire Resistance");
        let cold = parse_shared("+11% to Cold Resistance");
        assert_ne!(fire.mods, cold.mods);
    }

    #[test]
    fn differently_cased_lines_parse_equal() {
        // The parser lower-cases and squashes the line itself, so equal results stay correct.
        let plain = parse_shared("+13% to Fire Resistance");
        let spaced = parse_shared("+13%  to  fire resistance");
        assert_eq!(plain.mods, spaced.mods);
    }

    #[test]
    fn recursive_presence_line_does_not_reenter_borrows() {
        let line = "You and Allies in your Presence have +10% to Fire Resistance";
        let result = parse_shared(line);
        assert_eq!(*result, parse_uncached(line));
    }

    #[test]
    fn cold_concurrent_threads_share_one_cached_arc() {
        let line = "+29% to Chaos Resistance";
        let barrier = Arc::new(Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    parse_shared(line)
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
    }
}
