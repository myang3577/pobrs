//! Cancellation tests for gem DPS ranking.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::tests::ranking_state;
use crate::evaluate::evaluate_parallel;
use crate::{BuildError, CancelToken, GemRankStat};

type Failure = Box<dyn std::error::Error>;

#[test]
fn canceled_gem_ranking_stops_with_an_error_and_does_not_cache() -> Result<(), Failure> {
    let mut state = ranking_state(&[])?;
    let snapshot = state.gem_ranking_snapshot(0, 1)?;
    let cancel = CancelToken::new();
    cancel.cancel();

    let computed = snapshot.compute(GemRankStat::CombinedDps, &cancel);
    assert!(
        matches!(computed, Err(BuildError::Canceled)),
        "{computed:?}"
    );

    let ranked = state.rank_gems(0, 1, GemRankStat::CombinedDps, &cancel);
    assert!(matches!(ranked, Err(BuildError::Canceled)), "{ranked:?}");
    assert_eq!(
        state.cached_gem_ranking(0, 1, GemRankStat::CombinedDps)?,
        None
    );

    assert!(
        snapshot
            .compute(GemRankStat::CombinedDps, &CancelToken::new())
            .is_ok()
    );
    Ok(())
}

#[test]
fn cancel_token_stops_parallel_evaluation_between_candidates() {
    let items = [1_u32, 2, 3, 4, 5, 6];
    let cancel = CancelToken::new();
    let evaluated = AtomicUsize::new(0);

    let results = evaluate_parallel(
        &items,
        1,
        || (),
        |(), &item| {
            (!cancel.is_canceled()).then(|| {
                evaluated.fetch_add(1, Ordering::Relaxed);
                cancel.cancel();
                item
            })
        },
    );

    assert_eq!(evaluated.load(Ordering::Relaxed), 1);
    assert_eq!(results, [1]);
    assert!(matches!(cancel.check(), Err(BuildError::Canceled)));
}
