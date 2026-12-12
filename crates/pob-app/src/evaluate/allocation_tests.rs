//! Tests for the passive point budgets of the active spec.

use pob_core::Game;

use super::{AllocationCounts, PlayerProgress, UnifiedCalcOutput, WeaponSetPointCounts};
use crate::AppState;
use crate::edit_tests::state_with;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn point_budgets_follow_upstream_build_progress() -> TestResult {
    let poe1 = state_with(
        r#"<PathOfBuilding><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2"/></Tree></PathOfBuilding>"#,
    )?;
    let mut output = UnifiedCalcOutput::poe1_stats([("ExtraPoints", 3.0)]);
    let counts = poe1.allocation_counts(Some(&output))?;
    assert_eq!((counts.max_points, counts.max_ascendancy), (125, 8));
    assert_eq!(counts.weapon_sets, None);

    let poe2 = state_with(
        r#"<PathOfBuilding2><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2,3,4,5,6"><WeaponSet1 nodes="2,3,9"/><WeaponSet2 nodes="4"/></Spec></Tree></PathOfBuilding2>"#,
    )?;
    output.game = Game::Poe2;
    output
        .stats
        .insert("PassivePointsToWeaponSetPoints".to_owned(), 2.0);
    let counts = poe2.allocation_counts(Some(&output))?;
    assert_eq!((counts.points, counts.budget_points), (6, 5));
    assert_eq!(counts.max_points, 126);
    assert_eq!(
        counts.weapon_sets,
        Some(WeaponSetPointCounts {
            set1: 2,
            set2: 1,
            max: 26,
        })
    );
    assert_eq!(poe2.allocation_counts(None)?.max_points, 123);
    assert_eq!(
        AppState::new().allocation_counts(None)?,
        AllocationCounts::default()
    );

    output
        .stats
        .insert("ExtraPoints".to_owned(), f64::from(u32::MAX));
    output.stats.insert(
        "PassivePointsToWeaponSetPoints".to_owned(),
        f64::from(u32::MAX),
    );
    let saturated = poe2.allocation_counts(Some(&output))?;
    assert_eq!(saturated.max_points, u32::MAX);
    assert_eq!(saturated.weapon_sets.map(|ws| ws.max), Some(u32::MAX));
    Ok(())
}

#[test]
fn allocation_counts_uses_total_as_points_when_tree_is_not_loaded() -> TestResult {
    let xml = r#"<PathOfBuilding><Build level="80" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4,65536"/></Tree>
</PathOfBuilding>"#;
    let state = state_with(xml)?;
    assert_eq!(
        state.allocation_counts(None)?,
        AllocationCounts {
            points: 5,
            ascendancy: 0,
            total: 5,
            budget_points: 5,
            max_points: 122,
            max_ascendancy: 8,
            weapon_sets: None,
            progress: PlayerProgress {
                required_level: 6,
                act: Some(1),
                quest_points: Some(0),
                extra_points: 0,
                labyrinth: None,
            },
            // Without game data there is no price.
            gold_per_point: 0,
        }
    );
    Ok(())
}
