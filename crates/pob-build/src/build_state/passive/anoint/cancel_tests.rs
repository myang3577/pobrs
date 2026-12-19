use pob_core::Game;

use super::super::tests::TestResult;
use super::power_stat::PowerStat;
use super::rank_anoints;
use super::tests::{build_xml, state_for};
use crate::{BuildError, CancelToken};

#[test]
fn canceled_token_aborts_anoint_ranking() -> TestResult {
    let state = state_for(Game::Poe1, true, &build_xml(Game::Poe1, None, "", ""))?;
    let snapshot = state.anoint_ranking_snapshot(0)?;
    let cancel = CancelToken::new();
    cancel.cancel();

    assert!(matches!(
        rank_anoints(&snapshot, PowerStat::Life, None, &cancel),
        Err(BuildError::Canceled)
    ));
    assert!(matches!(
        rank_anoints(&snapshot, PowerStat::Life, Some("titan"), &cancel),
        Err(BuildError::Canceled)
    ));
    assert!(matches!(
        snapshot.compute_batch(PowerStat::Life, &cancel),
        Err(BuildError::Canceled)
    ));
    Ok(())
}
