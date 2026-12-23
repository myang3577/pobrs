//! Base, rarity, catalyst, and anoint rules.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde_json::json;

use super::super::{
    TestResult, anoint, apply, craft_build, craft_build_with_bases, craft_state, load_bases, raw,
    set_bundle_fields,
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
        p.catalyst_quality = Some(20);
    })?;
    let crafted = craft_state(&state)?;
    assert_eq!(
        crafted.catalyst_options.get(3),
        Some(&CatalystOption {
            name: "Uul-Netol's".into(),
            modifiers: "Physical".into(),
            base_id: "Metadata/Items/Currency/CurrencyJewelleryQualityPhysical".into(),
        })
    );
    assert_eq!(crafted.catalyst.as_deref(), Some("Uul-Netol's"));
    assert_eq!(crafted.catalyst_quality, Some(20));
    assert_eq!(crafted.max_catalyst_quality, 20);
    assert!(
        raw(&state)?
            .text
            .contains("Catalyst: Uul-Netol's\nCatalystQuality: 20")
    );
    for (name, quality) in [("Fertile", 20), ("Flesh", 21)] {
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
    let options = craft_state(&jewel)?.catalyst_options;
    assert_eq!(options.len(), 13);
    assert_eq!(
        options.get(3).map(|catalyst| catalyst.base_id.as_str()),
        Some("Metadata/Items/Currency/CurrencyJewelQualityPhysical")
    );
    Ok(())
}

#[test]
fn poe2_catalyst_quality_limit_comes_from_item_mods() -> TestResult {
    let cases = [
        ("Breach Ring", "Implicits: 1\n+20% to Maximum Quality", 40),
        (
            "Refined Breach Ring",
            "Implicits: 1\n+25% to Maximum Quality",
            45,
        ),
        (
            "Breach Ring",
            "Implicits: 1\n+20% to Maximum Quality\n+20% to Maximum Quality",
            60,
        ),
        ("Breach Ring", "Implicits: 1\nMaximum Quality is 40%", 40),
        ("Breach Ring", "Implicits: 1\n+10% to Fire Resistance", 20),
        (
            "Breach Ring",
            "Variant: One\nVariant: Two\nSelected Variant: 2\nImplicits: 1\n{variant:1}+20% to Maximum Quality",
            20,
        ),
    ];
    for (base, body, expected_max) in cases {
        let text = format!("Item Class: Rings\nRarity: RARE\nLoop\n{base}\n{body}");
        let mut state = craft_build_with_bases(Game::Poe2, &text)?;
        assert_eq!(
            craft_state(&state)?.max_catalyst_quality,
            expected_max,
            "{text}"
        );
        apply(&mut state, |p| {
            p.catalyst = Some(Some("Flesh".into()));
            p.catalyst_quality = Some(expected_max);
        })?;
        assert_eq!(craft_state(&state)?.catalyst_quality, Some(expected_max));
        assert!(matches!(
            apply(&mut state, |p| {
                p.catalyst_quality = Some(expected_max + 1);
            }),
            Err(BuildError::InvalidInput(_))
        ));
    }
    let poe1_ring = craft_build_with_bases(
        Game::Poe1,
        "Rarity: RARE\nLoop\nBreach Ring\nImplicits: 1\n+20% to Maximum Quality",
    )?;
    assert_eq!(craft_state(&poe1_ring)?.max_catalyst_quality, 20);
    Ok(())
}

#[test]
fn poe2_over_cap_catalyst_quality_survives_catalyst_switch() -> TestResult {
    let text = "Item Class: Rings\nRarity: RARE\nLoop\nBreach Ring\nCatalyst: Flesh\nCatalystQuality: 50\nImplicits: 1\n+20% to Maximum Quality";
    let mut state = craft_build_with_bases(Game::Poe2, text)?;
    let initial = craft_state(&state)?;
    assert_eq!(initial.catalyst.as_deref(), Some("Flesh"));
    assert_eq!(initial.catalyst_quality, Some(50));
    assert_eq!(initial.max_catalyst_quality, 40);

    apply(&mut state, |p| {
        p.catalyst = Some(Some("Neural".into()));
    })?;
    let switched = craft_state(&state)?;
    assert_eq!(switched.catalyst.as_deref(), Some("Neural"));
    assert_eq!(switched.catalyst_quality, Some(50));
    assert!(
        raw(&state)?
            .text
            .contains("Catalyst: Neural\nCatalystQuality: 50")
    );

    assert!(matches!(
        apply(&mut state, |p| {
            p.catalyst_quality = Some(50);
        }),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(craft_state(&state)?.catalyst_quality, Some(50));

    apply(&mut state, |p| {
        p.catalyst_quality = Some(40);
    })?;
    assert_eq!(craft_state(&state)?.catalyst_quality, Some(40));
    Ok(())
}

/// Changing the exported implicit on a `PoE` 2 ring base changes the catalyst quality limit of a
/// crafted item of that base.
#[test]
fn poe2_breach_ring_catalyst_limit_follows_base_implicit_data() -> TestResult {
    let mut state =
        craft_build_with_bases(Game::Poe2, "Rarity: RARE\nBeads\nGold Amulet\nImplicits: 0")?;
    for (implicit, expected_max) in [
        (Some("+20% to Maximum Quality"), 40),
        (Some("+30% to Maximum Quality"), 50),
        (None, 20),
    ] {
        let mut breach_ring = pob_fixtures::item_base("Breach Ring", "Ring", &["ring"]);
        breach_ring["implicit"] = json!(implicit);
        set_bundle_fields(&mut state, Game::Poe2, &json!({ "bases": [breach_ring] }))?;
        let base = state
            .list_base_items(Game::Poe2)
            .into_iter()
            .find(|option| option.name == "Breach Ring")
            .ok_or("missing Breach Ring base option")?;
        let text = format!("Rarity: RARE\nLoop\nBreach Ring\n{}", base.lines.join("\n"));
        let raw = RawItem {
            id: 2,
            text,
            ..RawItem::default()
        };
        let craft = item_craft_state_with_data(Game::Poe2, &raw, state.game_data(Game::Poe2));
        assert_eq!(craft.max_catalyst_quality, expected_max, "{implicit:?}");
    }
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
