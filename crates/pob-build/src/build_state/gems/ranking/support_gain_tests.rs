//! Tests of the damage that the supports of a skill group add.

use super::tests::{gem_xml, ranking_data};
use crate::build_state::gems::edits_tests::skill_xml;
use crate::{BuildError, BuildState, CancelToken};

type Failure = Box<dyn std::error::Error>;

/// A main `Firebolt` group, then a `BigBolt` group with `second` supports.
fn state(second: &str) -> Result<BuildState, Failure> {
    let groups = format!(
        "<Skill enabled=\"true\">{}{}</Skill><Skill enabled=\"true\">{}{second}</Skill>",
        gem_xml("Firebolt"),
        gem_xml("Added Fire"),
        gem_xml("BigBolt"),
    );
    let mut state = BuildState::new();
    state.load_game_data(ranking_data()?);
    state.import_build(&skill_xml(&groups, true))?;
    Ok(state)
}

fn percents(state: &BuildState, group: usize) -> Result<Vec<(usize, f64)>, Failure> {
    let gains = state
        .support_gain_snapshot(group)?
        .compute(&CancelToken::new())?;
    gains
        .iter()
        .map(|gain| {
            let percent = gain.percent().ok_or("no damage without the support")?;
            Ok((gain.gem_index, percent.round()))
        })
        .collect()
}

#[test]
fn each_support_has_its_gain_for_the_skill_of_its_own_group() -> Result<(), Failure> {
    let supports = format!("{}{}", gem_xml("Controlled"), gem_xml("Weaken"));
    let state = state(&supports)?;
    let before = state.active_build().cloned();

    assert_eq!(percents(&state, 0)?, [(1, 20.0)]);
    assert_eq!(
        percents(&state, 1)?,
        [(1, 50.0), (2, -10.0)],
        "the group is not the main group"
    );
    assert_eq!(state.active_build().cloned(), before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn a_disabled_support_has_the_gain_that_it_would_add() -> Result<(), Failure> {
    let disabled = gem_xml("Controlled").replace("enabled=\"true\"", "enabled=\"false\"");
    let state = state(&disabled)?;
    let gains = state
        .support_gain_snapshot(1)?
        .compute(&CancelToken::new())?;
    assert_eq!(gains.len(), 1);
    assert!((gains[0].without - 250.0).abs() < 1e-6);
    assert!((gains[0].with - 375.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn an_unknown_group_and_a_canceled_request_give_an_error() -> Result<(), Failure> {
    let state = state(&gem_xml("Controlled"))?;
    assert!(state.support_gain_snapshot(2).is_err());
    let cancel = CancelToken::new();
    cancel.cancel();
    let canceled = state.support_gain_snapshot(1)?.compute(&cancel);
    assert!(matches!(canceled, Err(BuildError::Canceled)));
    Ok(())
}
