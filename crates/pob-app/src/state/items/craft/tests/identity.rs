//! Base, rarity, catalyst, and anoint rules.

use pob_core::Game;
use serde_json::json;

use super::{TestResult, anoint, apply, craft_build, load_bases, raw};
use crate::{AppError, item_craft_state};

#[test]
fn catalyst_accepts_jewellery_bases_and_anoint_rejects_ascendancy() -> TestResult {
    for (game, text) in [
        (Game::Poe1, "Rarity: RARE\nVise\nStygian Vise\nImplicits: 0"),
        (Game::Poe2, "Rarity: RARE\nBeads\nGold Amulet\nImplicits: 0"),
    ] {
        let mut state = craft_build(game, text)?;
        assert!(matches!(
            apply(&mut state, |p| p.anoint = Some(anoint(Some("Unstoppable")))),
            Err(AppError::InvalidInput(_))
        ));
    }
    let mut state = craft_build(Game::Poe1, "Rarity: RARE\nVise\nStygian Vise\nImplicits: 0")?;
    apply(&mut state, |p| {
        p.catalyst = Some(Some("Fertile".into()));
        p.catalyst_quality = Some(20);
    })?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&state)?)
            .catalyst
            .as_deref(),
        Some("Fertile")
    );
    load_bases(
        &mut state,
        json!([
            {"implicit_mod_types": [], "name": "Stygian Vise", "item_type": "Belt", "req_level": 1,
             "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["belt"]},
            {"implicit_mod_types": [], "name": "Plate Vest", "item_type": "Body Armour", "req_level": 1,
             "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["armour"]}
        ]),
    )?;
    apply(&mut state, |p| p.catalyst = Some(Some("Intrinsic".into())))?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&state)?)
            .catalyst
            .as_deref(),
        Some("Intrinsic")
    );
    assert!(matches!(
        apply(&mut state, |p| {
            p.base_name = Some("Plate Vest".into());
            p.catalyst = Some(Some("Fertile".into()));
        }),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn unidentified_base_swap_and_synthesised_rarity_downgrade() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let mut state = craft_build(game, "Rarity: UNIQUE\nLeather Belt\nUnidentified")?;
        assert!(matches!(
            apply(&mut state, |p| p.name = Some("Custom".into())),
            Err(AppError::InvalidInput(_))
        ));
        apply(&mut state, |p| p.base_name = Some("Heavy Belt".into()))?;
        assert_eq!(
            raw(&state)?.text,
            "Rarity: UNIQUE\nHeavy Belt\nUnidentified"
        );
    }
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nSynthesised Gold Amulet\nImplicits: 1\n+10 to Strength",
    )?;
    load_bases(
        &mut state,
        json!([{
            "implicit_mod_types": [],
            "name": "Gold Amulet", "item_type": "Amulet", "req_level": 8,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["amulet"]
        }]),
    )?;
    apply(&mut state, |p| p.rarity = Some("NORMAL".into()))?;
    let downgraded = raw(&state)?;
    assert!(downgraded.text.contains("Synthesised Item"));
    assert!(item_craft_state(Game::Poe1, downgraded).synthesised);
    Ok(())
}

#[test]
fn poe2_catalysts_apply_to_jewellery_and_jewels() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nBeads\nGold Amulet\nImplicits: 0\n{tags:life}+50 to maximum Life",
    )?;
    apply(&mut state, |p| {
        p.catalyst = Some(Some("uul-netol's".into()));
        p.catalyst_quality = Some(50);
    })?;
    let crafted = item_craft_state(Game::Poe2, raw(&state)?);
    assert!(crafted.can_catalyst);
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
            Err(AppError::InvalidInput(_))
        ));
    }
    let belt = craft_build(Game::Poe2, "Rarity: RARE\nSash\nHeavy Belt\nImplicits: 0")?;
    assert!(!item_craft_state(Game::Poe2, raw(&belt)?).can_catalyst);
    Ok(())
}
