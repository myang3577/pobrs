//! Bounded worker-pool parallel helpers using `std::thread::scope`.

use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

/// Returns the worker count for `item_count` jobs, bounded by `available_parallelism`.
pub(crate) fn worker_count(item_count: usize) -> usize {
    let cores = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    cores.min(item_count).max(1)
}

/// Maps `items` in parallel across a bounded scoped thread pool while preserving input order.
///
/// Stops claiming new items once any worker returns an error and returns the first error in
/// deterministic input order.
pub(crate) fn par_try_map<T, R, F>(items: &[T], work: F) -> Result<Vec<R>, String>
where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> Result<R, String> + Sync,
{
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let workers = worker_count(items.len());
    if workers == 1 {
        return items
            .iter()
            .enumerate()
            .map(|(idx, item)| work(idx, item))
            .collect();
    }
    let slots = run_pool(items, workers, &work);
    collect_ordered(slots, items.len())
}

fn run_worker<T, R, F>(
    items: &[T],
    next_idx: &AtomicUsize,
    failed: &AtomicBool,
    slots: &[Mutex<Option<Result<R, String>>>],
    work: &F,
) where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> Result<R, String> + Sync,
{
    while !failed.load(Ordering::Acquire) {
        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
        let Some(item) = items.get(idx) else {
            break;
        };
        let result = work(idx, item);
        if result.is_err() {
            failed.store(true, Ordering::Release);
        }
        store_slot(slots, idx, result);
    }
}

fn store_slot<R>(
    slots: &[Mutex<Option<Result<R, String>>>],
    idx: usize,
    result: Result<R, String>,
) {
    if let Some(slot) = slots.get(idx)
        && let Ok(mut guard) = slot.lock()
    {
        *guard = Some(result);
    }
}

fn run_pool<T, R, F>(items: &[T], workers: usize, work: &F) -> Vec<Mutex<Option<Result<R, String>>>>
where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> Result<R, String> + Sync,
{
    let next_idx = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let slots: Vec<Mutex<Option<Result<R, String>>>> =
        (0..items.len()).map(|_| Mutex::new(None)).collect();

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| run_worker(items, &next_idx, &failed, &slots, work));
        }
    });

    slots
}

fn collect_ordered<R>(
    slots: Vec<Mutex<Option<Result<R, String>>>>,
    expected: usize,
) -> Result<Vec<R>, String> {
    let mut first_err: Option<String> = None;
    let mut out = Vec::with_capacity(expected);
    for (idx, slot) in slots.into_iter().enumerate() {
        let entry = slot
            .into_inner()
            .map_err(|_| format!("parallel worker lock poisoned at item {idx}"))?;
        match entry {
            Some(Ok(value)) if first_err.is_none() => out.push(value),
            Some(Err(err)) if first_err.is_none() => first_err = Some(err),
            Some(Ok(_) | Err(_)) | None => {}
        }
    }
    if let Some(err) = first_err {
        return Err(err);
    }
    if out.len() != expected {
        return Err(format!(
            "parallel worker completed {} of {expected} items",
            out.len()
        ));
    }
    Ok(out)
}
