//! Full craft patches, undo and redo, pool items, and patch validation.

use pob_core::Game;
use serde_json::json;

use super::{TestResult, anoint, apply, assert_anoint, craft_build, life, load_bases, raw, tag};
use crate::edit_tests::doc;
use crate::{AnointPatch, AppError, AppState, ItemCraftPatch, item_craft_state};

#[test]
fn poe1_craft_round_trip_updates_equipped_item_and_anoint() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nIron Beads\nGold Amulet\nItem Level: 60\nNote: Keep this\n         Implicits: 1\n+12 to Dexterity\n+(10-30) to maximum Life\n<ModRange id=\"2\" range=\"1\"/>",
    )?;
    let original = raw(&state)?.clone();
    let before = life(&state)?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            rarity: Some("unique".into()),
            name: Some("Silver Beads".into()),
            base_name: Some("Jade Amulet".into()),
            quality: Some(30),
            corrupted: Some(true),
            mirrored: Some(true),
            anoint: Some(anoint(Some("heavy buffer"))),
            catalyst: Some(Some("fertile".into())),
            catalyst_quality: Some(20),
            influences: Some(vec!["Elder".into(), "Eater of Worlds".into()]),
            synthesised: Some(true),
            sockets: Some("r-g-b w a".into()),
            add_mod: Some(tag("implicit", "+5 to Intelligence")),
            ..ItemCraftPatch::default()
        },
    )?;
    let updated = raw(&state)?.clone();
    let metadata = item_craft_state(Game::Poe1, &updated);
    assert_eq!(metadata.rarity, "UNIQUE");
    assert_eq!(metadata.name, "Silver Beads");
    assert_eq!(metadata.base_name, "Jade Amulet");
    assert_eq!(metadata.quality, Some(30));
    assert!(metadata.corrupted && metadata.mirrored && metadata.synthesised);
    assert_eq!(metadata.catalyst.as_deref(), Some("Fertile"));
    assert_eq!(metadata.catalyst_quality, Some(20));
    assert_eq!(metadata.influences, ["Elder", "Eater of Worlds"]);
    assert_eq!(metadata.sockets, "R-G-B W A");
    assert_eq!(
        metadata.anoints.first().map(String::as_str),
        Some("Heavy Buffer")
    );
    assert!(updated.text.contains("Implicits: 3"));
    assert!(updated.text.contains("Note: Keep this"));
    assert_eq!(updated.mod_ranges[0].id, 4);
    assert_anoint(&state, true)?;
    assert!((life(&state)? - before - 100.0).abs() <= 1e-6);

    state.undo()?;
    assert_eq!(raw(&state)?, &original);
    assert_anoint(&state, false)?;
    state.redo()?;
    assert_eq!(raw(&state)?, &updated);
    assert_anoint(&state, true)?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            anoint: Some(anoint(None)),
            catalyst: Some(None),
            influences: Some(Vec::new()),
            synthesised: Some(false),
            remove_mod_index: Some(0),
            add_mod: Some(tag("fractured", "+8 to Intelligence")),
            ..ItemCraftPatch::default()
        },
    )?;
    let raw = raw(&state)?;
    assert!(raw.text.contains("Implicits: 1"));
    assert_eq!(raw.mod_ranges[0].id, 2);
    assert!(raw.text.contains("{fractured}+8 to Intelligence"));
    let metadata = item_craft_state(Game::Poe1, raw);
    assert!(metadata.catalyst.is_none() && metadata.catalyst_quality.is_none());
    assert!(!metadata.synthesised && metadata.influences.is_empty());
    assert_anoint(&state, false)?;
    Ok(())
}

#[test]
fn poe2_craft_sets_sockets_and_instills_and_clears_flags() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: MAGIC\nJade Amulet\nItem Level: 60\nSockets: S\nSockets: J\nRune: Test Rune\n         Implicits: 1\n{rune}+15% to Fire Resistance\n+14 to maximum Life",
    )?;
    let before = raw(&state)?.clone();
    state.update_item_craft(
        1,
        ItemCraftPatch {
            rarity: Some("RARE".into()),
            name: Some("Storm Beads".into()),
            base_name: Some("Gold Amulet".into()),
            quality: Some(25),
            twice_corrupted: Some(true),
            mirrored: Some(true),
            sockets: Some("s s s j".into()),
            anoint: Some(anoint(Some("Heavy Buffer"))),
            add_mod: Some(tag("crafted", "+5 to Strength")),
            ..ItemCraftPatch::default()
        },
    )?;
    let after = raw(&state)?.clone();
    let metadata = item_craft_state(Game::Poe2, &after);
    assert_eq!(metadata.name, "Storm Beads");
    assert_eq!(metadata.base_name, "Gold Amulet");
    assert_eq!(metadata.quality, Some(25));
    assert!(metadata.corrupted && metadata.twice_corrupted && metadata.mirrored);
    assert!(after.text.contains("Sockets: S S S J\nRune: Test Rune"));
    assert!(after.text.contains("Implicits: 2"));
    assert!(
        !metadata
            .mods
            .iter()
            .any(|line| line.text.contains("Fire Resistance"))
    );
    assert_anoint(&state, true)?;

    let crafted = metadata
        .mods
        .iter()
        .position(|line| line.tag == "crafted")
        .ok_or("missing crafted line")?;
    state.update_item_craft(
        1,
        ItemCraftPatch {
            corrupted: Some(false),
            mirrored: Some(false),
            anoint: Some(anoint(None)),
            remove_mod_index: Some(crafted),
            add_mod: Some(tag("explicit", "+5 to Dexterity")),
            ..ItemCraftPatch::default()
        },
    )?;
    let metadata = item_craft_state(Game::Poe2, raw(&state)?);
    assert!(!metadata.corrupted && !metadata.twice_corrupted && !metadata.mirrored);
    assert!(raw(&state)?.text.contains("Implicits: 1"));
    assert!(metadata.mods.contains(&tag("explicit", "+5 to Dexterity")));
    assert_anoint(&state, false)?;

    state.undo()?;
    assert_eq!(raw(&state)?, &after);
    state.undo()?;
    assert_eq!(raw(&state)?, &before);
    state.redo()?;
    assert_eq!(raw(&state)?, &after);
    Ok(())
}

#[test]
fn craft_adds_and_removes_first_mods_of_pool_item() -> TestResult {
    let mut state = craft_build(Game::Poe2, "Rarity: NORMAL\nJade Amulet")?;
    let id = state
        .add_item("Item Class: Amulets\nRarity: NORMAL\nGold Amulet\n--------\nItem Level: 70\n")?;
    state.update_item_craft(
        id,
        ItemCraftPatch {
            anoint: Some(anoint(Some("Heavy Buffer"))),
            add_mod: Some(tag("explicit", "+15 to Dexterity")),
            ..ItemCraftPatch::default()
        },
    )?;
    let item = &doc(&state)?.items[1];
    assert!(
        item.text
            .contains("Implicits: 1\n{enchant}Allocates Heavy Buffer\n+15 to Dexterity")
    );
    assert_eq!(item.id, id);
    assert_anoint(&state, false)?;
    state.update_item_craft(
        id,
        ItemCraftPatch {
            remove_mod_index: Some(1),
            ..ItemCraftPatch::default()
        },
    )?;
    assert!(!doc(&state)?.items[1].text.contains("+15 to Dexterity"));
    Ok(())
}

#[test]
fn craft_rejects_invalid_patches_without_recording_edits() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: RARE\nBeads\nGold Amulet")?;
    let before = raw(&state)?.clone();
    let patches = [
        ItemCraftPatch {
            name: Some("Injected\nCorrupted".into()),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            anoint: Some(anoint(Some("Unknown Node"))),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            quality: Some(31),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            catalyst: Some(Some("Unknown".into())),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            sockets: Some("R--G".into()),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            twice_corrupted: Some(true),
            ..ItemCraftPatch::default()
        },
        ItemCraftPatch {
            remove_mod_index: Some(0),
            ..ItemCraftPatch::default()
        },
    ];
    for patch in patches {
        assert!(matches!(
            state.update_item_craft(1, patch),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(raw(&state)?, &before);
        assert!(!state.can_undo());
    }
    Ok(())
}

#[test]
fn crafting_patch_json_distinguishes_omitted_and_null_fields() -> TestResult {
    let omitted: ItemCraftPatch = serde_json::from_value(json!({}))?;
    let clear: ItemCraftPatch =
        serde_json::from_value(json!({"anoint": {"slot": 1, "notable": null}, "catalyst": null}))?;
    assert_eq!(omitted.anoint, None);
    assert_eq!(omitted.catalyst, None);
    assert_eq!(
        clear.anoint,
        Some(AnointPatch {
            slot: 1,
            notable: None
        })
    );
    assert_eq!(clear.catalyst, Some(None));
    assert_eq!(serde_json::to_value(omitted)?.get("catalyst"), None);
    assert_eq!(
        serde_json::to_value(clear)?.get("catalyst"),
        Some(&serde_json::Value::Null)
    );
    Ok(())
}

#[test]
fn craft_removal_indexes_match_metadata_with_loaded_flask_bases() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: MAGIC\nGranite Flask\nImplicits: 0\n+1500 to Armour\n+5 to Strength",
    )?;
    load_bases(
        &mut state,
        json!([{
            "implicit_mod_types": [],
            "name": "Granite Flask", "item_type": "Flask", "req_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "tags": ["flask"],
            "flask": {"life": 0, "mana": 0, "duration": 5, "charges_used": 1, "charges_max": 5,
                      "buff": ["+1500 to Armour"]}
        }]),
    )?;
    let metadata = item_craft_state(Game::Poe1, raw(&state)?);
    let index = metadata
        .mods
        .iter()
        .position(|line| line.text == "+5 to Strength")
        .ok_or("missing strength line")?;
    apply(&mut state, |p| p.remove_mod_index = Some(index))?;
    let text = &raw(&state)?.text;
    assert!(text.contains("+1500 to Armour"));
    assert!(!text.contains("+5 to Strength"));
    Ok(())
}

fn assert_anoint_rejected(game: Game, items: &[&str]) -> TestResult {
    for text in items {
        let mut state = craft_build(game, text)?;
        assert_eq!(item_craft_state(game, raw(&state)?).anoint_slots, 0);
        assert!(matches!(
            apply(&mut state, |p| {
                p.anoint = Some(anoint(Some("Heavy Buffer")));
            }),
            Err(AppError::InvalidInput(_))
        ));
    }
    Ok(())
}

#[test]
fn anoints_and_capabilities_are_limited_by_item_type_in_both_games() -> TestResult {
    // Non-anointable PoE 1 items reject setting an anoint, while clearing an existing one works.
    assert_anoint_rejected(
        Game::Poe1,
        &[
            "Rarity: RARE\nDoom Bite\nSteel Ring\nImplicits: 0\n+20 to maximum Life",
            "Rarity: RARE\nIron Shell\nAstral Plate\nImplicits: 0\n+60 to maximum Life",
            "Rarity: RARE\nReaver\nVaal Axe\nImplicits: 0\n+20 to Strength",
            "Rarity: RARE\nWolf Fang\nChieftain Talisman\nTalisman Tier: 2\nImplicits: 0\n+20 to maximum Life",
        ],
    )?;

    let mut imported_ring = craft_build(
        Game::Poe1,
        "Rarity: RARE\nLegacy Band\nSteel Ring\nImplicits: 1\n{crafted}Allocates Heavy Buffer",
    )?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&imported_ring)?).anoint_slots,
        0
    );
    apply(&mut imported_ring, |p| p.anoint = Some(anoint(None)))?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&imported_ring)?).anoints,
        Vec::<String>::new()
    );

    // Blight unique body armour with "This item can be anointed by Cassia" allows anointing.
    let mut blight_body = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nSporeguard\nSaint's Hauberk\nImplicits: 0\nThis item can be anointed by Cassia",
    )?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&blight_body)?).anoint_slots,
        1
    );
    apply(&mut blight_body, |p| {
        p.anoint = Some(anoint(Some("Heavy Buffer")));
    })?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&blight_body)?)
            .anoints
            .first()
            .map(String::as_str),
        Some("Heavy Buffer")
    );

    // PoE 2: Amulets and Raven-Touched items allow instilling; Rings and Talisman weapons reject.
    assert_anoint_rejected(
        Game::Poe2,
        &[
            "Rarity: RARE\nIron Band\nIron Ring\nImplicits: 0\n+10 to Strength",
            "Rarity: RARE\nWild Fang\nFeral Talisman\nImplicits: 0\n+10 to Strength",
        ],
    )?;
    let mut raven = craft_build(
        Game::Poe2,
        "Rarity: UNIQUE\nRaven Crown\nGreathelm\nImplicits: 0\nRaven-Touched",
    )?;
    assert_eq!(item_craft_state(Game::Poe2, raw(&raven)?).anoint_slots, 1);
    apply(&mut raven, |p| {
        p.anoint = Some(anoint(Some("Heavy Buffer")));
    })?;
    assert_eq!(
        item_craft_state(Game::Poe2, raw(&raven)?)
            .anoints
            .first()
            .map(String::as_str),
        Some("Heavy Buffer")
    );

    // Capability flags for jewel, ring, and body armour.
    let jewel = craft_build(
        Game::Poe1,
        "Rarity: RARE\nEye\nCobalt Jewel\n+10 to Intelligence",
    )?;
    let jewel_state = item_craft_state(Game::Poe1, raw(&jewel)?);
    assert!(
        jewel_state.anoint_slots == 0
            && !jewel_state.can_catalyst
            && !jewel_state.can_influence
            && !jewel_state.can_socket
    );
    let ring = craft_build(
        Game::Poe1,
        "Rarity: RARE\nBand\nSteel Ring\n+10 to Strength",
    )?;
    let ring_state = item_craft_state(Game::Poe1, raw(&ring)?);
    assert!(
        ring_state.anoint_slots == 0
            && ring_state.can_catalyst
            && ring_state.can_influence
            && !ring_state.can_socket
    );
    let body = craft_build(
        Game::Poe1,
        "Rarity: RARE\nShell\nAstral Plate\n+50 to maximum Life",
    )?;
    let body_state = item_craft_state(Game::Poe1, raw(&body)?);
    assert!(
        body_state.anoint_slots == 0
            && !body_state.can_catalyst
            && body_state.can_influence
            && body_state.can_socket
    );
    Ok(())
}

#[test]
fn an_item_can_have_several_anoints() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: UNIQUE\nStranglegasp\nOnyx Amulet\nImplicits: 1\n{crafted}Allocates Heavy Buffer\n\
         Can have 3 additional Enchantment Modifiers",
    )?;
    let set = |state: &mut AppState, slot, notable: Option<&str>| {
        let notable = notable.map(str::to_owned);
        apply(state, |p| p.anoint = Some(AnointPatch { slot, notable }))
    };
    set(&mut state, 1, Some("Heavy Buffer"))?;
    let craft = item_craft_state(Game::Poe1, raw(&state)?);
    assert_eq!(craft.anoint_slots, 4);
    assert_eq!(craft.anoints, ["Heavy Buffer", "Heavy Buffer"]);

    // Another anoint of the same slot replaces the line, and the other one stays.
    state.update_item_text(
        "Amulet",
        &raw(&state)?.text.replacen("Heavy Buffer", "Beef", 1),
    )?;
    set(&mut state, 1, Some("Heavy Buffer"))?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&state)?).anoints,
        ["Beef", "Heavy Buffer"]
    );
    set(&mut state, 0, None)?;
    assert_eq!(
        item_craft_state(Game::Poe1, raw(&state)?).anoints,
        ["Heavy Buffer"]
    );
    assert!(raw(&state)?.text.contains("Implicits: 1\n"));
    assert!(set(&mut state, 4, Some("Heavy Buffer")).is_err());
    Ok(())
}

#[test]
fn poe2_sockets_set_the_rune_and_jewel_socket_counts() -> TestResult {
    let mut state = craft_build(
        Game::Poe2,
        "Rarity: RARE\nStorm Beads\nJade Amulet\nSockets: S\nSockets: J\nRune: Test Rune\n+14 to maximum Life",
    )?;
    assert_eq!(item_craft_state(Game::Poe2, raw(&state)?).sockets, "S J");

    let patch = |sockets: &str| ItemCraftPatch {
        sockets: Some(sockets.into()),
        ..ItemCraftPatch::default()
    };
    state.update_item_craft(1, patch("S S J J"))?;
    assert_eq!(
        item_craft_state(Game::Poe2, raw(&state)?).sockets,
        "S S J J"
    );
    state.update_item_craft(1, patch("S"))?;
    assert_eq!(item_craft_state(Game::Poe2, raw(&state)?).sockets, "S");
    assert!(state.update_item_craft(1, patch("J J J J J J J")).is_err());
    Ok(())
}
