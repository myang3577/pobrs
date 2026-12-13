//! Thread-pool helper for parallel build evaluations.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// Worker threads that one evaluation request uses on this host: the hardware parallelism, at
/// most `max`.
pub(crate) fn available_workers(max: usize) -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(max)
}

/// Evaluates every item on up to `workers` threads that take the next item when they are free.
/// Each thread makes its own state with `init` once. Items without a result are skipped. The
/// order of the results depends on the thread scheduling.
pub(crate) fn evaluate_parallel<'i, T, S, R>(
    items: &'i [T],
    workers: usize,
    init: impl Fn() -> S + Sync,
    evaluate: impl Fn(&mut S, &'i T) -> Option<R> + Sync,
) -> Vec<R>
where
    T: Sync,
    R: Send,
{
    if items.is_empty() {
        return Vec::new();
    }
    let workers = workers.min(items.len()).max(1);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut state = init();
        let mut results = Vec::new();
        while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
            results.extend(evaluate(&mut state, item));
        }
        results
    };
    if workers == 1 {
        return work();
    }
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .flatten()
            .collect()
    })
}
