//! Modifiers of the minion and of the player in the Calcs tab.

use pob_core::CalcRequest;
use pob_core::mod_db::{ModQuery, ModType};
use pob_poe1::calc::{Poe1GameData, calculate_request};

use super::fixtures::{SUMMON_GROUP, World, minion_constants, minion_data};
use crate::calc::fixtures::START_NODE;
use crate::{Node, Spec, TestResult, build_xml, tree};

const LIFE: Node = Node(
    2,
    "Life",
    "notable",
    &[
        "10% increased maximum Life",
        "Minions have 50% increased maximum Life",
    ],
);

/// Increased life from all sources and from the passive tree, of the skills `groups`.
fn increased_life(
    groups: &str,
    queries_minion: bool,
) -> Result<[f64; 2], Box<dyn std::error::Error>> {
    let query = |source: Option<&str>| ModQuery {
        names: vec!["Life".to_owned()],
        mod_type: Some(ModType::Inc),
        cfg: None,
        enemy: false,
        actor: None,
        source: source.map(str::to_owned),
    };
    let (all, from_tree) = (query(None), query(Some("Tree")));
    let request = CalcRequest {
        queries: &[&all, &from_tree],
        queries_minion,
        ..CalcRequest::default()
    };
    let game = Poe1GameData {
        tree: &tree(&[START_NODE, LIFE])?,
        data: &minion_data()?,
        constants: &minion_constants()?,
    };
    let build = build_xml(&Spec {
        groups,
        nodes: &[2],
        ..Spec::default()
    })?;
    let mods = calculate_request(&build, &game, &request)?.mods;
    Ok([mods[0].total, mods[1].total])
}

#[test]
fn the_modifiers_are_those_of_the_selected_actor() -> TestResult {
    assert_eq!(increased_life(SUMMON_GROUP, false)?, [10.0, 10.0]);
    assert_eq!(increased_life(SUMMON_GROUP, true)?, [50.0, 50.0]);
    // Without a minion, the player is the only actor.
    assert_eq!(increased_life("", true)?, [10.0, 10.0]);
    Ok(())
}

#[test]
fn a_minion_has_the_flags_of_a_minion_and_no_gem() -> TestResult {
    let out = World::new()?.run(SUMMON_GROUP)?;
    assert!(out.minion_skill.has_flag("minionSkill"));
    assert!(!out.skill.has_flag("minionSkill"));
    assert_eq!(out.stat("GemLevel"), 1.0);
    assert!(!out.stats.contains_key("Minion.GemLevel"));
    Ok(())
}
