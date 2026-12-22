//! Modifiers of the minion and of the player in the Calcs tab.

use pob_core::CalcRequest;
use pob_core::mod_db::{ModQuery, ModType};
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_request};
use serde_json::json;

use super::fixtures::{SUMMON_GROUP, World, minion_constants, minion_data};
use crate::calc::fixtures::START_NODE;
use crate::{Gear, Node, Spec, TestResult, build_xml, item, tree};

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
        is_list: false,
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
        parser: crate::parser(),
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

/// The text lines of the breakdown `name`.
fn lines(out: &Poe1CalcOutput, name: &str) -> Vec<String> {
    out.breakdowns
        .as_ref()
        .map_or_default(|b| b.lines_of(name).to_vec())
}

#[test]
fn the_minion_has_its_own_breakdowns() -> TestResult {
    let spec = Spec {
        groups: SUMMON_GROUP,
        nodes: &[2],
        ..Spec::default()
    };
    let out = World::new()?.calcs(&spec, &[START_NODE, LIFE])?;
    // `doActorLifeMana` of the minion (`CalcPerform.lua:93-114`), which the Calcs tab shows
    // as `Minion.Life`.
    assert_eq!(
        lines(&out, "Minion.Life"),
        ["200 ^8(base)", "x 1.50 ^8(increased/reduced)", "= 300"]
    );
    assert_eq!(lines(&out, "Life")[1], "x 1.10 ^8(increased/reduced)");
    Ok(())
}

#[test]
fn a_minion_crit_chance_names_the_main_weapon_of_the_parent() -> TestResult {
    let mut world = World::new()?;
    let parent_crit = json!({
        "name": "AttackCritIsEqualToParentMainHand", "mod_type": "FLAG", "value": true,
        "flags": 0, "keyword_flags": 0, "tags": []
    });
    world.minion("TestMinion", json!({ "mod_list": [parent_crit] }));
    let crit = Node(
        2,
        "Crit",
        "notable",
        &["Minions have 50% increased Critical Strike Chance"],
    );
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0"]),
    }];
    let spec = Spec {
        gear: &gear,
        groups: SUMMON_GROUP,
        nodes: &[2],
        ..Spec::default()
    };
    let out = world.calcs(&spec, &[START_NODE, crit])?;
    // `CalcOffence.lua:3185-3197`: the 5% of the Rusted Sword of the player.
    let expected = [
        "5 ^8(base from parent main weapon)",
        "x 1.50 ^8(increased/reduced)",
        "= 7.50% ^8(crit chance)",
    ];
    assert_eq!(lines(&out, "Minion.PreEffectiveCritChance"), expected);
    Ok(())
}
