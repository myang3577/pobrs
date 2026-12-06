use pob_core::Game;
use serde_json::json;

use super::tests::{TestResult, asc_node, test_bundle_with_masteries, test_class, test_node};
use crate::evaluate::active_spec;
use crate::{AppState, GameBundle};

/// Two classes: Marauder (start 1 -> 2 -> 3[mastery], ascendancies Juggernaut 10->11 and
/// Berserker 12->13) and Witch (start 20 -> 21, ascendancy Necromancer 30).
fn migration_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut mastery = test_node(3, "Life Mastery", "mastery", &[], &[]);
    mastery["mastery_effect_ids"] = json!([500]);
    test_bundle_with_masteries(
        Game::Poe1,
        "test",
        &[
            test_class(1, "Marauder", 1, &["Juggernaut", "Berserker"]),
            test_class(3, "Witch", 20, &["Necromancer"]),
        ],
        &json!([]),
        &[
            test_node(1, "Marauder Start", "class_start", &[2], &[]),
            test_node(2, "Marauder Path", "normal", &[3], &["+10 to Strength"]),
            mastery,
            asc_node(10, "Juggernaut", "ascendancy_start", "Juggernaut", &[11]),
            asc_node(11, "Unbreakable", "notable", "Juggernaut", &[]),
            asc_node(12, "Berserker", "ascendancy_start", "Berserker", &[13]),
            asc_node(13, "Aspect of Carnage", "notable", "Berserker", &[]),
            test_node(20, "Witch Start", "class_start", &[21], &[]),
            test_node(21, "Witch Path", "normal", &[], &["+10 to Intelligence"]),
            asc_node(30, "Necromancer", "ascendancy_start", "Necromancer", &[]),
        ],
        &json!({"500": ["+50 to maximum Life"]}),
    )
}

const MARAUDER_JUGG_XML: &str = "\
<PathOfBuilding><Build level=\"50\" className=\"Marauder\" ascendClassName=\"Juggernaut\"/>\
<Tree activeSpec=\"1\"><Spec classId=\"1\" ascendClassId=\"1\" \
nodes=\"1,2,3,10,11\" masteryEffects=\"{3,500}\"/></Tree></PathOfBuilding>";

#[test]
fn class_switch_swaps_start_nodes_prunes_orphans_and_undoes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    let original_spec = active_spec(state.active_build().ok_or("missing")?)
        .ok_or("spec")?
        .clone();

    state.set_build_header(50, "Witch", Some("Necromancer".to_owned()), None)?;
    let switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(switched.nodes, vec![20, 30]);
    assert_eq!(switched.mastery_effects, Vec::<(u32, u32)>::new());

    state.undo()?;
    let restored = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(restored, &original_spec);
    Ok(())
}

#[test]
fn ascendancy_switch_keeps_main_tree_and_swaps_ascendancy_nodes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(migration_bundle()?);
    state.import_build(MARAUDER_JUGG_XML)?;

    state.set_build_header(50, "Marauder", Some("Berserker".to_owned()), None)?;
    let switched = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(switched.nodes, vec![1, 2, 3, 12]);
    assert_eq!(switched.mastery_effects, vec![(3, 500)]);

    state.set_build_header(50, "Marauder", None, None)?;
    let cleared = active_spec(state.active_build().ok_or("missing")?).ok_or("spec")?;
    assert_eq!(cleared.nodes, vec![1, 2, 3]);
    Ok(())
}
