//! Bounded cache for evaluations.

/// Most buckets of an evaluation cache. One bucket holds the results of one key.
pub(super) const EVAL_CACHE_CAPACITY: usize = 8;

/// Bounded cache of evaluation results by key, least recently used first. A bucket holds one
/// result slot for each of the `N` stats of its key.
#[derive(Debug)]
pub(super) struct EvalCache<K, R, const N: usize> {
    pub(super) entries: Vec<(K, [Option<R>; N])>,
}

impl<K: PartialEq, R: Clone, const N: usize> EvalCache<K, R, N> {
    pub(super) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the cached result in `slot` and makes its bucket the most recently used.
    pub(super) fn get(&mut self, key: &K, slot: usize) -> Option<R> {
        let position = self.entries.iter().position(|(known, slots)| {
            known == key && slots.get(slot).is_some_and(Option::is_some)
        })?;
        let entry = self.entries.remove(position);
        let result = entry.1.get(slot).cloned().flatten();
        self.entries.push(entry);
        result
    }

    /// Adds the calculated slots of `results` to the bucket of `key` and makes it the most
    /// recently used. The least recently used bucket goes when the cache is full.
    pub(super) fn put(&mut self, key: K, results: &[Option<R>; N]) {
        let mut slots = self
            .entries
            .iter()
            .position(|(known, _)| *known == key)
            .map_or_else(
                || std::array::from_fn(|_| None),
                |position| self.entries.remove(position).1,
            );
        for (slot, result) in slots.iter_mut().zip(results) {
            if result.is_some() {
                slot.clone_from(result);
            }
        }
        if self.entries.len() >= EVAL_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push((key, slots));
    }
}
