//! Tests for the desktop stat breakdown command and `BuildView.supported_breakdown_stats`.

use pob_core::Game;

use crate::DesktopState;
use crate::tests::{loaded_state, test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn assert_game_breakdown(
    state: &DesktopState,
    expected_stat: &str,
    absent_stat: &str,
    expect_item_source: bool,
) -> TestResult {
    let view = state.build_view()?.ok_or("missing build view")?;
    let supported = &view.supported_breakdown_stats;
    assert!(supported.iter().any(|s| s == expected_stat));
    assert!(!supported.iter().any(|s| s == absent_stat));

    let breakdown = state
        .stat_breakdown("Str")?
        .ok_or("missing Str breakdown")?;
    assert_eq!(breakdown.stat_key, "Str");
    assert_eq!(Some(breakdown.final_value), view.stats.get("Str").copied());
    assert!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source.starts_with("Tree:"))
    );
    assert_eq!(
        breakdown
            .entries
            .iter()
            .any(|e| e.source.starts_with("Item:")),
        expect_item_source
    );
    Ok(())
}

#[test]
fn stat_breakdown_returns_none_without_build_or_bundle() -> TestResult {
    let state = test_state();
    assert_eq!(state.stat_breakdown("Life")?, None);

    state.import_build(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
    )?;
    assert_eq!(state.stat_breakdown("Life")?, None);
    Ok(())
}

#[test]
fn stat_breakdown_reads_poe1_sources_and_reports_supported_stats() -> TestResult {
    let state = loaded_state()?;
    assert_game_breakdown(&state, "SpellBlockChance", "Spirit", true)?;
    assert_eq!(state.stat_breakdown("NotAStat")?, None);
    Ok(())
}

#[test]
fn stat_breakdown_reads_poe2_sources_and_reports_poe2_supported_stats() -> TestResult {
    let state = test_state();
    let mut bundle = test_bundle_internal(Game::Poe2)?;
    bundle.tree.classes[0].name = "Sorceress".to_owned();
    state.lock()?.load_bundle(bundle);
    state.import_build(
        "<PathOfBuilding2><Build level=\"12\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1,2\"/></Tree>\
         </PathOfBuilding2>",
    )?;
    assert_game_breakdown(&state, "Spirit", "SpellBlockChance", false)
}
