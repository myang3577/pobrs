//! Base, rarity, catalyst, and anoint rules.

use pob_core::Game;
use serde_json::json;

use super::super::{
    TestResult, anoint, apply, craft_build, craft_build_with_bases, craft_state, load_bases, raw,
};
use crate::{BuildError, CatalystOption, item_craft_state, item_craft_state_with_data};

#[test]
fn catalyst_accepts_jewelry_bases_and_anoint_rejects_ascendancy() -> TestResult {
    for (game, text) in [
        (Game::Poe1, "Rarity: RARE\nVise\nStygian Vise\nImplicits: 0"),
        (Game::Poe2, "Rarity: RARE\nBeads\nGold Amulet\nImplicits: 0"),
    ] {
        let mut state = craft_build_with_bases(game, text)?;
        assert!(matches!(
            apply(&mut state, |p| p.anoint = Some(anoint(Some("Unstoppable")))),
            Err(BuildError::InvalidInput(_))
        ));
    }
    let mut state =
        craft_build_with_bases(Game::Poe1, "Rarity: RARE\nVise\nStygian Vise\nImplicits: 0")?;
    apply(&mut state, |p| {
        p.catalyst = Some(Some("Fertile".into()));
        p.catalyst_quality = Some(20);
    })?;
    assert_eq!(craft_state(&state)?.catalyst.as_deref(), Some("Fertile"));
    load_bases(
        &mut state,
        &json!([
            {"implicit_mod_types": [], "name": "Stygian Vise", "item_type": "Belt", "req_level": 1,
             "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["belt"]},
            {"implicit_mod_types": [], "name": "Plate Vest", "item_type": "Body Armour", "req_level": 1,
             "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["armour"]}
        ]),
    )?;
    apply(&mut state, |p| p.catalyst = Some(Some("Intrinsic".into())))?;
    assert_eq!(craft_state(&state)?.catalyst.as_deref(), Some("Intrinsic"));
    Ok(())
}

#[test]
fn unidentified_title_and_synthesized_rarity_downgrade() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let mut state = craft_build(game, "Rarity: UNIQUE\nLeather Belt\nUnidentified")?;
        assert!(matches!(
            apply(&mut state, |p| p.name = Some("Custom".into())),
            Err(BuildError::InvalidInput(_))
        ));
    }
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nSynthesised Gold Amulet\nImplicits: 1\n+10 to Strength",
    )?;
    load_bases(
        &mut state,
        &json!([{
            "implicit_mod_types": [],
            "name": "Gold Amulet", "item_type": "Amulet", "req_level": 8,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["amulet"]
        }]),
    )?;
    apply(&mut state, |p| p.rarity = Some("NORMAL".into()))?;
    let downgraded = raw(&state)?;
    assert!(downgraded.text.contains("Synthesised Item"));
    assert!(item_craft_state(Game::Poe1, downgraded).synthesized);
    Ok(())
}

#[test]
fn poe2_catalysts_apply_to_jewelry_and_jewels() -> TestResult {
    let mut state = craft_build_with_bases(
        Game::Poe2,
        "Rarity: RARE\nBeads\nGold Amulet\nImplicits: 0\n{tags:life}+50 to maximum Life",
    )?;
    apply(&mut state, |p| {
        p.catalyst = Some(Some("uul-netol's".into()));
        p.catalyst_quality = Some(50);
    })?;
    let crafted = craft_state(&state)?;
    assert_eq!(
        crafted.catalyst_options.get(3),
        Some(&CatalystOption {
            name: "Uul-Netol's".into(),
            modifiers: "Physical".into(),
        })
    );
    assert_eq!(crafted.catalyst.as_deref(), Some("Uul-Netol's"));
    assert_eq!(crafted.catalyst_quality, Some(50));
    assert!(
        raw(&state)?
            .text
            .contains("Catalyst: Uul-Netol's\nCatalystQuality: 50")
    );
    for (name, quality) in [("Fertile", 20), ("Flesh", 51)] {
        assert!(matches!(
            apply(&mut state, |p| {
                p.catalyst = Some(Some(name.into()));
                p.catalyst_quality = Some(quality);
            }),
            Err(BuildError::InvalidInput(_))
        ));
    }
    let belt = craft_build_with_bases(Game::Poe2, "Rarity: RARE\nSash\nHeavy Belt\nImplicits: 0")?;
    assert_eq!(craft_state(&belt)?.catalyst_options, []);
    let jewel = craft_build_with_bases(
        Game::Poe2,
        "Item Class: Jewels\nRarity: RARE\nEye\nEmerald\nImplicits: 0",
    )?;
    assert_eq!(craft_state(&jewel)?.catalyst_options.len(), 13);
    Ok(())
}

/// The item classes of the catalysts in the game data decide which items take them.
#[test]
fn poe2_catalyst_item_classes_come_from_the_game_data() -> TestResult {
    let text = "Item Class: Jewels\nRarity: RARE\nEye\nEmerald\nImplicits: 0";
    let state = craft_build_with_bases(Game::Poe2, text)?;
    let mut data = state
        .game_data(Game::Poe2)
        .cloned()
        .ok_or("missing game data")?;
    let raw = raw(&state)?;
    let options = item_craft_state_with_data(Game::Poe2, raw, Some(&data)).catalyst_options;
    assert_eq!(options.len(), 13);
    for catalyst in &mut data.data.catalysts {
        catalyst.item_classes.retain(|class| class != "Jewels");
    }
    assert_eq!(
        item_craft_state_with_data(Game::Poe2, raw, Some(&data)).catalyst_options,
        []
    );
    Ok(())
}
