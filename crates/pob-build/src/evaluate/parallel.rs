//! Thread-pool helper for parallel build evaluations, and their cancellation.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use crate::BuildError;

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

/// A shared flag that asks a long calculation to stop. The calculation checks the flag before
/// each work item, such as a node or a seed, and then returns [`BuildError::Canceled`].
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that is not canceled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks every calculation that holds a clone of this token to stop.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`Self::cancel`] was called.
    #[must_use]
    pub fn is_canceled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// [`BuildError::Canceled`] when the token is canceled.
    pub(crate) fn check(&self) -> Result<(), BuildError> {
        if self.is_canceled() {
            Err(BuildError::Canceled)
        } else {
            Ok(())
        }
    }
}
