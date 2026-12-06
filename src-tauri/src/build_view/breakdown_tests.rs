//! Tests for the desktop stat breakdown command and `BuildView.supported_breakdown_stats`.

use pob_app::CalcsSkillTarget;
use pob_core::Game;
use serde_json::json;

use crate::DesktopState;
use crate::gems_tests::{ranking_gem, skill, spell_state};
use crate::tests::{loaded_state, test_bundle_internal, test_state};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Target that keeps the main skill of the build.
const MAIN: CalcsSkillTarget = CalcsSkillTarget {
    group_index: None,
    active_skill: None,
    skill_part: None,
};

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
        .stat_breakdown("Str", &MAIN)?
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
    assert_eq!(state.stat_breakdown("Life", &MAIN)?, None);

    state.import_build(
        "<PathOfBuilding><Build level=\"1\" className=\"Marauder\"/></PathOfBuilding>",
    )?;
    assert_eq!(state.stat_breakdown("Life", &MAIN)?, None);
    Ok(())
}

#[test]
fn stat_breakdown_reads_poe1_sources_and_reports_supported_stats() -> TestResult {
    let state = loaded_state()?;
    assert_game_breakdown(&state, "SpellBlockChance", "Spirit", true)?;
    assert_eq!(state.stat_breakdown("NotAStat", &MAIN)?, None);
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
    assert_game_breakdown(&state, "Spirit", "ImpaleDPS", false)
}

/// State with two spell groups in Full DPS. The second group deals three times the damage.
fn two_spell_state() -> Result<DesktopState, Box<dyn std::error::Error>> {
    spell_state(
        &json!([ranking_gem("Firebolt", false), ranking_gem("Blaze", false)]),
        &json!([skill("Firebolt", 100.0, None), skill("Blaze", 300.0, None)]),
        &["Firebolt", "Blaze"],
    )
}

fn group_target(group_index: usize) -> CalcsSkillTarget {
    CalcsSkillTarget {
        group_index: Some(group_index),
        ..CalcsSkillTarget::default()
    }
}

#[test]
fn inspect_calcs_of_another_group_keeps_the_build_unchanged() -> TestResult {
    let state = two_spell_state()?;
    let before = state.build_view()?.ok_or("missing build view")?;
    let main_dps = before
        .stats
        .get("TotalDPS")
        .copied()
        .ok_or("missing TotalDPS")?;

    let inspected = state.inspect_calcs(&group_target(1))?;
    let other_dps = inspected
        .stats
        .get("TotalDPS")
        .copied()
        .ok_or("missing TotalDPS")?;
    assert!(other_dps > main_dps, "{other_dps} <= {main_dps}");
    assert_eq!(state.inspect_calcs(&MAIN)?.stats, before.stats);

    let breakdown = state
        .stat_breakdown("TotalDPS", &group_target(1))?
        .ok_or("missing TotalDPS breakdown")?;
    assert_eq!(breakdown.final_value, other_dps);

    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.main_socket_group, 1);
    assert_eq!(after.stats, before.stats);
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn full_dps_skill_rows_reach_the_build_view_and_inspection() -> TestResult {
    let state = two_spell_state()?;
    let view = state.build_view()?.ok_or("missing build view")?;
    let names: Vec<_> = view
        .full_dps_skills
        .iter()
        .map(|row| (row.group_index, row.skill_name.as_str()))
        .collect();
    assert_eq!(names, [(0, "Firebolt"), (1, "Blaze")]);
    let combined: f64 = view
        .full_dps_skills
        .iter()
        .map(|row| row.combined_dps)
        .sum();
    let full_dps = view
        .stats
        .get("FullDPS")
        .copied()
        .ok_or("missing FullDPS")?;
    assert!(
        (combined - full_dps).abs() < 1e-6,
        "{combined} != {full_dps}"
    );

    let json = serde_json::to_value(&view)?;
    assert_eq!(json["full_dps_skills"][1]["skill_name"], "Blaze");
    assert_eq!(json["skills"][1]["active_skill_gems"], json!([0]));
    assert_eq!(
        state.inspect_calcs(&group_target(1))?.full_dps_skills,
        view.full_dps_skills
    );
    Ok(())
}

#[test]
fn inspect_calcs_rejects_targets_that_do_not_exist() -> TestResult {
    let state = two_spell_state()?;
    let invalid = [
        group_target(2),
        CalcsSkillTarget {
            active_skill: Some(2),
            ..group_target(0)
        },
        CalcsSkillTarget {
            skill_part: Some(2),
            ..group_target(0)
        },
    ];
    for target in invalid {
        assert!(state.inspect_calcs(&target).is_err(), "{target:?}");
    }
    let single_part = CalcsSkillTarget {
        active_skill: Some(1),
        skill_part: Some(1),
        ..group_target(1)
    };
    assert!(state.inspect_calcs(&single_part).is_ok());
    assert!(!state.is_dirty());

    assert!(test_state().inspect_calcs(&MAIN).is_err());
    Ok(())
}
