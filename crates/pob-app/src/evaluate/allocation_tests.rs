//! Tests for the passive point budgets of the active spec.

use std::collections::BTreeMap;

use pob_core::Game;

use super::{AllocationCounts, UnifiedCalcOutput, WeaponSetPointCounts};
use crate::AppState;
use crate::edit_tests::state_with;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn point_budgets_follow_upstream_build_progress() -> TestResult {
    let poe1 = state_with(
        r#"<PathOfBuilding><Build level="80"/><Tree activeSpec="1"><Spec nodes="1,2"/></Tree></PathOfBuilding>"#,
    )?;
    let mut output = UnifiedCalcOutput {
        game: Game::Poe1,
        stats: [("ExtraPoints".to_owned(), 3.0)].into(),
        flags: BTreeMap::new(),
        strings: BTreeMap::new(),
        warnings: Vec::new(),
        group_spirit_reservations: None,
        full_dps_skills: Vec::new(),
    };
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
