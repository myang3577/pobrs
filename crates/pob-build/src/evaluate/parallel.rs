//! Thread-pool helper for parallel build evaluations, their cancellation, and their progress.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::thread;

use crate::BuildError;

/// Worker threads that one evaluation request uses on this host: the hardware parallelism, at
/// most `max`.
#[must_use]
pub fn available_workers(max: usize) -> usize {
    thread::available_parallelism()
        .map_or(1, usize::from)
        .min(max)
}

/// Evaluates every item on up to `workers` threads that take the next item when they are free.
/// Each thread makes its own state with `init` once. Items without a result are skipped. The
/// order of the results depends on the thread scheduling.
pub fn evaluate_parallel<'i, T, S, R>(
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

    /// The flag, `true` after [`Self::cancel`], for calculations outside of this crate.
    #[must_use]
    pub fn flag(&self) -> &AtomicBool {
        &self.0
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

/// The percentage of a long calculation that is done, which another thread reads while the
/// calculation runs.
#[derive(Debug, Clone, Default)]
pub struct WorkProgress(Arc<AtomicU8>);

impl WorkProgress {
    /// Progress at 0%.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The whole percentage that is done, from 0 to 100.
    #[must_use]
    pub fn percent(&self) -> u8 {
        self.0.load(Ordering::Relaxed)
    }

    /// Raises the progress to `done` of `total` work items, rounded down. No work is 100%.
    /// The progress never goes back: workers count an item and then report it, so a slower
    /// worker can report a lower count after a faster one.
    pub fn advance(&self, done: usize, total: usize) {
        let percent = (done.min(total) * 100).checked_div(total).unwrap_or(100);
        self.0
            .fetch_max(u8::try_from(percent).unwrap_or(100), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::WorkProgress;

    #[test]
    fn progress_rounds_the_done_share_down() {
        let progress = WorkProgress::new();
        assert_eq!(progress.percent(), 0);
        progress.advance(1, 3);
        assert_eq!(progress.percent(), 33);
        progress.advance(3, 3);
        assert_eq!(progress.percent(), 100);
        progress.advance(0, 0);
        assert_eq!(progress.percent(), 100);
    }

    #[test]
    fn a_late_lower_count_does_not_lower_the_progress() {
        let progress = WorkProgress::new();
        progress.advance(2, 2);
        progress.advance(1, 2);
        assert_eq!(progress.percent(), 100);
    }
}
