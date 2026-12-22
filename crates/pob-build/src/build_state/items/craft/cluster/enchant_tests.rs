//! Tests for the enchantments of an existing cluster jewel.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde_json::json;

use super::{ClusterNotablePlace, ClusterPatch, ClusterState};
use crate::build_state::items::craft::tests::{TestResult, apply, craft_build, raw};
use crate::{BuildState, item_craft_state_with_data};

fn medium_cluster() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nCobalt Seed\nMedium Cluster Jewel\nItem Level: 80\nImplicits: 4\n\
         {enchant}Adds 4 Passive Skills\n{enchant}1 Added Passive Skill is a Jewel Socket\n\
         {enchant}Added Small Passive Skills grant: 10% increased Area Damage\n\
         Corrupted Blood cannot be inflicted on you\n\
         Added Small Passive Skills grant: below the implicits\n\
         1 Added Passive Skill is Assert Dominance",
    )?;
    let mut game_data = state.game_data(Game::Poe1).cloned().ok_or("no game data")?;
    game_data.data.cluster_jewels =
        serde_json::from_value(json!([pob_fixtures::cluster_jewel(json!(
            {"base_name": "Medium Cluster Jewel", "size": "Medium", "min_nodes": 4, "max_nodes": 6,
             "max_notables": 2, "max_sockets": 1,
             "skills": [
                 {"id": "affliction_aura_effect", "name": "Aura Effect",
                  "tag": "affliction_aura_effect", "stats": [],
                  "enchant": ["Added Small Passive Skills grant: 3% increased effect",
                      "Added Small Passive Skills grant: second line"]},
                 {"id": "affliction_area_damage", "name": "Area Damage",
                  "tag": "affliction_area_damage", "stats": [],
                  "enchant": ["Added Small Passive Skills grant: 10% increased Area Damage"]}
             ]}
        ))]))?;
    state.load_game_data(game_data);
    Ok(state)
}

fn cluster_of(state: &BuildState) -> Result<ClusterState, Box<dyn std::error::Error>> {
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    item_craft_state_with_data(Game::Poe1, raw(state)?, Some(game_data))
        .cluster
        .ok_or_else(|| "no cluster controls".into())
}

#[test]
fn the_enchantments_of_a_cluster_jewel_change_and_its_modifiers_stay() -> TestResult {
    let mut state = medium_cluster()?;
    let before = cluster_of(&state)?;
    assert_eq!(before.skill_id.as_deref(), Some("affliction_area_damage"));
    assert_eq!(
        (
            before.passive_count,
            before.min_passives,
            before.max_passives
        ),
        (4, 4, 6)
    );
    let names: Vec<_> = before.skills.iter().map(|skill| &skill.name).collect();
    assert_eq!(names, ["Area Damage", "Aura Effect"]);

    apply(&mut state, |patch| {
        patch.cluster = Some(ClusterPatch {
            skill_id: "affliction_aura_effect".to_owned(),
            passive_count: 5,
        });
    })?;
    let text = raw(&state)?.text.clone();
    assert!(
        text.contains("Cluster Jewel Skill: affliction_aura_effect\nCluster Jewel Node Count: 5")
    );
    assert!(text.contains(
        "Implicits: 5\nCorrupted Blood cannot be inflicted on you\n\
         {enchant}Adds 5 Passive Skills\n{enchant}1 Added Passive Skill is a Jewel Socket\n\
         {enchant}Added Small Passive Skills grant: 3% increased effect\n\
         {enchant}Added Small Passive Skills grant: second line\n\
         1 Added Passive Skill is Assert Dominance"
    ));
    let after = cluster_of(&state)?;
    assert_eq!(after.skill_id.as_deref(), Some("affliction_aura_effect"));
    assert_eq!(after.passive_count, 5);

    let too_many = ClusterPatch {
        skill_id: "affliction_aura_effect".to_owned(),
        passive_count: 7,
    };
    assert!(apply(&mut state, |patch| patch.cluster = Some(too_many)).is_err());
    Ok(())
}

#[test]
fn a_unique_cluster_jewel_has_no_enchantment_controls() -> TestResult {
    let mut state = medium_cluster()?;
    apply(&mut state, |patch| patch.rarity = Some("UNIQUE".to_owned()))?;
    assert!(cluster_of(&state).is_err());
    Ok(())
}

#[test]
fn a_two_line_cluster_enchant_can_be_resized_without_a_skill_property() -> TestResult {
    let skill = "affliction_axe_and_sword_damage";
    let axe = "Added Small Passive Skills grant: Axe Attacks deal 12% increased Damage with Hits and Ailments";
    let sword = "Added Small Passive Skills grant: Sword Attacks deal 12% increased Damage with Hits and Ailments";
    let mut state = craft_build(
        Game::Poe1,
        &format!(
            "Rarity: RARE\nGale Seed\nLarge Cluster Jewel\nImplicits: 3\n\
             Adds 8 Passive Skills\n2 Added Passive Skills are Jewel Sockets\n{axe}\n{sword}\n\
             1 Added Passive Skill is Feed the Fury"
        ),
    )?;
    let mut game_data = state.game_data(Game::Poe1).cloned().ok_or("no game data")?;
    game_data.data.cluster_jewels =
        serde_json::from_value(json!([pob_fixtures::cluster_jewel(json!({
            "base_name": "Large Cluster Jewel", "size": "Large", "min_nodes": 8, "max_nodes": 12,
            "max_notables": 3, "max_sockets": 2,
            "skills": [{"id": skill, "name": "Axe and Sword Damage", "tag": skill, "stats": [],
                        "enchant": [axe, sword]}]
        }))]))?;
    state.load_game_data(game_data);
    let before = cluster_of(&state)?;
    assert_eq!(before.skill_id.as_deref(), Some(skill));
    assert_eq!(before.passive_count, 8);

    apply(&mut state, |patch| {
        patch.cluster = Some(ClusterPatch {
            skill_id: skill.to_owned(),
            passive_count: 9,
        });
    })?;
    let text = &raw(&state)?.text;
    assert_eq!(text.matches(axe).count(), 1);
    assert_eq!(text.matches(sword).count(), 1);
    assert!(text.contains("1 Added Passive Skill is Feed the Fury"));
    assert_eq!(cluster_of(&state)?.passive_count, 9);
    Ok(())
}

#[test]
fn a_crafted_large_cluster_and_megalomaniac_list_their_notable_positions() -> TestResult {
    // The ring layouts and the notable order come from the game data.
    let state = craft_build(Game::Poe1, "Rarity: RARE\nX\nLarge Cluster Jewel")?;
    let game_data = state.game_data(Game::Poe1).ok_or("no game data")?;
    let large = "Rarity: RARE\nDoom Spiral\nLarge Cluster Jewel\nCrafted: true\nImplicits: 2\n\
                 {enchant}Adds 8 Passive Skills\n\
                 {enchant}2 Added Passive Skills are Jewel Sockets\n\
                 1 Added Passive Skill is Wizardry\n1 Added Passive Skill is Adrenaline";
    let positions = |text: &str| {
        let raw = RawItem {
            text: text.to_owned(),
            ..RawItem::default()
        };
        item_craft_state_with_data(Game::Poe1, &raw, Some(game_data))
            .cluster_notable_positions
            .into_iter()
            .map(|notable| (notable.name, notable.place))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        positions(large),
        [
            ("Adrenaline".to_owned(), ClusterNotablePlace::Back),
            ("Wizardry".to_owned(), ClusterNotablePlace::Front),
        ]
    );
    // Upstream lists the positions of a large cluster only when it crafts the item.
    assert_eq!(
        positions(&large.replace("Crafted: true\n", "")),
        [] as [(String, ClusterNotablePlace); 0]
    );
    let megalomaniac = "Rarity: UNIQUE\nMegalomaniac\nMedium Cluster Jewel\nImplicits: 0\n\
                        Adds 4 Passive Skills\n1 Added Passive Skill is Adrenaline";
    assert_eq!(positions(megalomaniac).len(), 1);
    Ok(())
}
