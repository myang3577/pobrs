use pob_core::Game;
use serde_json::json;

use super::controls::item_controls_meta;
use crate::tests::bundle;
use crate::{AppError, AppState, GameBundle, UnifiedCalcOutput, evaluate_build};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn eval(state: &AppState) -> Result<UnifiedCalcOutput, Box<dyn std::error::Error>> {
    let doc = state.active_build().ok_or("missing build")?;
    let game_bundle = state.bundle(doc.game).ok_or("missing bundle")?;
    Ok(evaluate_build(doc, game_bundle)?)
}

fn poe2_rune_bundle() -> Result<GameBundle, Box<dyn std::error::Error>> {
    let mut game_bundle = bundle(Game::Poe2)?;
    game_bundle.data.bases = serde_json::from_value(json!([
        {
            "name": "Expert Hexer's Robe",
            "item_type": "Body Armour",
            "sub_type": "Energy Shield",
            "req_level": 65,
            "req_str": 0,
            "req_dex": 0,
            "req_int": 100,
            "hidden": false,
            "tags": ["body_armour", "armour"],
            "armour": {"armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0, "energy_shield_min": 100, "energy_shield_max": 120, "ward_min": 0, "ward_max": 0, "block_chance": 0.0, "movement_penalty": 0.0}
        },
        {
            "name": "Broad Greataxe",
            "item_type": "Two Handed Axe",
            "sub_type": null,
            "req_level": 10,
            "req_str": 20,
            "req_dex": 0,
            "req_int": 0,
            "hidden": false,
            "tags": ["two_hand_weapon", "weapon"],
            "weapon": {"phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 13, "reload_time_base": null}
        }
    ]))?;
    game_bundle.data.runes = serde_json::from_value(json!([
        {
            "name": "Desert Rune",
            "slots": [
                {"slot": "armour", "kind": "Rune", "lines": ["+12% to Fire Resistance"], "bonded": []},
                {"slot": "weapon", "kind": "Rune", "lines": ["Adds 7 to 11 Fire Damage"], "bonded": []}
            ]
        },
        {
            "name": "Storm Rune",
            "slots": [
                {"slot": "armour", "kind": "Rune", "lines": ["+12% to Lightning Resistance"], "bonded": []}
            ]
        },
        {
            "name": "Iron Rune",
            "slots": [
                {"slot": "weapon", "kind": "Rune", "lines": ["20% increased Physical Damage"], "bonded": []}
            ]
        }
    ]))?;
    let json = serde_json::to_string(&game_bundle.data)?;
    game_bundle.data = serde_json::from_str(&json)?;
    Ok(game_bundle)
}

const POE2_ARMOUR_XML: &str = "\
<PathOfBuilding2><Build level=\"20\" className=\"Witch\"/>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Solace Shroud\n\
Expert Hexer's Robe\n\
Item Level: 75\n\
Sockets: S S\n\
Implicits: 0\n\
{range:0.5}+(40-80) to maximum Life\n\
</Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>\
</PathOfBuilding2>";

const POE2_INFERRED_RUNE_XML: &str = "\
<PathOfBuilding2><Build level=\"20\" className=\"Witch\"/>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Ember Shroud\n\
Expert Hexer's Robe\n\
Item Level: 75\n\
Sockets: S S\n\
Implicits: 1\n\
{rune}+12% to Fire Resistance\n\
{range:0.5}+(40-80) to maximum Life\n\
</Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>\
</PathOfBuilding2>";

#[test]
fn poe2_rune_socketing_validates_updates_calc_and_undoes() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(poe2_rune_bundle()?);
    state.import_build(POE2_ARMOUR_XML)?;

    let before_fire = eval(&state)?.stat("FireResist").unwrap_or(0.0);
    let raw = &state.active_build().ok_or("missing")?.items[0];
    let data = &state.bundle(Game::Poe2).ok_or("bundle")?.data;
    let meta = item_controls_meta(Game::Poe2, raw, Some(data));
    assert_eq!(meta.rune_sockets, 2);
    assert_eq!(meta.runes, vec![None, None]);
    assert_eq!(meta.compatible_runes, vec!["Desert Rune", "Storm Rune"]);

    // Rejects weapon-only rune on body armour, unknown rune, and out-of-range socket.
    assert!(matches!(
        state.set_item_rune(1, 0, Some("Iron Rune".to_owned())),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_item_rune(1, 0, Some("Missing Rune".to_owned())),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_item_rune(1, 2, Some("Desert Rune".to_owned())),
        Err(AppError::InvalidInput(_))
    ));

    // Socketing a compatible rune updates metadata, exported XML, and calculated FireResist.
    state.set_item_rune(1, 0, Some("Desert Rune".to_owned()))?;
    let after_fire = eval(&state)?.stat("FireResist").unwrap_or(0.0);
    assert!((after_fire - (before_fire + 12.0)).abs() < 1e-6);

    let exported = crate::export::build_to_xml(state.active_build().ok_or("missing")?);
    let mut reimported = AppState::new();
    reimported.load_bundle(poe2_rune_bundle()?);
    reimported.import_build(&exported)?;
    let re_meta = item_controls_meta(
        Game::Poe2,
        &reimported.active_build().ok_or("missing")?.items[0],
        Some(&reimported.bundle(Game::Poe2).ok_or("bundle")?.data),
    );
    assert_eq!(re_meta.runes, vec![Some("Desert Rune".to_owned()), None]);

    state.undo()?;
    let undone_fire = eval(&state)?.stat("FireResist").unwrap_or(0.0);
    assert!((undone_fire - before_fire).abs() < 1e-6);
    Ok(())
}

#[test]
fn clearing_inferred_poe2_rune_writes_explicit_none_and_prevents_resurrection() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(poe2_rune_bundle()?);
    state.import_build(POE2_INFERRED_RUNE_XML)?;

    let before_fire = eval(&state)?.stat("FireResist").unwrap_or(0.0);
    let data = &state.bundle(Game::Poe2).ok_or("bundle")?.data;
    let initial_meta = item_controls_meta(
        Game::Poe2,
        &state.active_build().ok_or("missing")?.items[0],
        Some(data),
    );
    assert_eq!(
        initial_meta.runes,
        vec![Some("Desert Rune".to_owned()), None]
    );
    // Rune lines have no `<ModRange>` IDs in PoE 2, so the explicit Life line is ID 1.
    assert_eq!(initial_meta.rollable_mods.len(), 1);
    assert_eq!(initial_meta.rollable_mods[0].line_id, 1);

    state.set_item_rune(1, 0, None)?;
    let item = &state.active_build().ok_or("missing")?.items[0];
    assert!(item.text.contains("Rune: None"));
    let cleared_meta = item_controls_meta(
        Game::Poe2,
        item,
        Some(&state.bundle(Game::Poe2).ok_or("bundle")?.data),
    );
    assert_eq!(cleared_meta.runes, vec![None, None]);
    let after_fire = eval(&state)?.stat("FireResist").unwrap_or(0.0);
    assert!((after_fire - (before_fire - 12.0)).abs() < 1e-6);
    Ok(())
}

const POE2_TWO_INFERRED_RUNES_XML: &str = "\
<PathOfBuilding2><Build level=\"20\" className=\"Witch\"/>\
<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
Storm Shroud\n\
Expert Hexer's Robe\n\
Item Level: 75\n\
Sockets: S S\n\
Implicits: 2\n\
{rune}+12% to Fire Resistance\n\
{rune}+12% to Lightning Resistance\n\
</Item><ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>\
</PathOfBuilding2>";

#[test]
fn clearing_an_inferred_rune_without_game_data_is_rejected_and_keeps_other_runes() -> TestResult {
    let mut state = AppState::new();
    state.import_build(POE2_TWO_INFERRED_RUNES_XML)?;
    let before = state.active_build().ok_or("missing")?.items[0].text.clone();

    let result = state.set_item_rune(1, 0, None);
    assert!(
        matches!(&result, Err(AppError::InvalidInput(msg)) if msg.contains("load PoE 2 game data")),
        "{result:?}"
    );
    assert_eq!(state.active_build().ok_or("missing")?.items[0].text, before);

    state.load_bundle(poe2_rune_bundle()?);
    let item = &state.active_build().ok_or("missing")?.items[0];
    let data = &state.bundle(Game::Poe2).ok_or("bundle")?.data;
    let meta = item_controls_meta(Game::Poe2, item, Some(data));
    assert_eq!(
        meta.runes,
        vec![
            Some("Desert Rune".to_owned()),
            Some("Storm Rune".to_owned())
        ]
    );

    state.set_item_rune(1, 0, None)?;
    let item = &state.active_build().ok_or("missing")?.items[0];
    let data = &state.bundle(Game::Poe2).ok_or("bundle")?.data;
    let cleared = item_controls_meta(Game::Poe2, item, Some(data));
    assert_eq!(cleared.runes, vec![None, Some("Storm Rune".to_owned())]);
    Ok(())
}

#[test]
fn variant_edit_updates_xml_and_text_preserves_alts_and_rejects_groups() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe1)?);
    state.import_build(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\" variant=\"1\" variantAlt=\"2\">Rarity: UNIQUE\n\
         Test Belt\n\
         Leather Belt\n\
         Variant: Fire\n\
         Variant: Cold\n\
         Selected Variant: 1\n\
         Has Alt Variant: true\n\
         Selected Alt Variant: 2\n\
         Implicits: 0\n\
         {variant:1}+30 to maximum Life\n\
         {variant:2}+50 to maximum Life\n\
         </Item><ItemSet id=\"1\"><Slot name=\"Belt\" itemId=\"1\"/></ItemSet></Items>\
         </PathOfBuilding>",
    )?;

    let life_v1 = eval(&state)?.stat("Life").unwrap_or(0.0);
    state.set_item_variant(1, 2)?;
    let item = &state.active_build().ok_or("missing")?.items[0];
    assert_eq!(item.variant, Some(2));
    assert_eq!(item.variant_alt, Some(2));
    assert!(item.text.contains("Selected Variant: 2"));
    assert!(item.text.contains("Selected Alt Variant: 2"));
    // Variant 1 + alt 2 had both +30 and +50 Life; switching primary to 2 leaves only +50 Life.
    let life_v2 = eval(&state)?.stat("Life").unwrap_or(0.0);
    assert!((life_v1 - life_v2 - 30.0).abs() < 1e-6);

    // Rejects invalid variant ID and grouped/versioned items.
    assert!(matches!(
        state.set_item_variant(1, 3),
        Err(AppError::InvalidInput(_))
    ));
    let grouped_id = state.add_item(
        "Rarity: UNIQUE\nGrouped Relic\nLeather Belt\n\
         Version: 3.20\nVersion: 3.25\nVariant: A\nVariant: B\nImplicits: 0\n\
         {version:1}{group:1}{variant:1}+10 to maximum Life\n\
         {version:2}{group:1}{variant:2}+20 to maximum Life",
    )?;
    let grouped_meta = item_controls_meta(
        Game::Poe1,
        state
            .active_build()
            .ok_or("missing")?
            .items
            .iter()
            .find(|i| i.id == grouped_id)
            .ok_or("grouped item")?,
        None,
    );
    assert!(grouped_meta.uses_variant_groups);
    assert!(matches!(
        state.set_item_variant(grouped_id, 1),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn mod_range_updates_legacy_text_and_value_ranges_preserving_unrelated_entries() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe1)?);
    state.import_build(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\n\
         Viper Band\n\
         Coral Ring\n\
         Implicits: 1\n\
         +(20-30) to maximum Life\n\
         {range:0.5}+(40-60) to maximum Life\n\
         +15(10-20) to Strength\n\
         <ModRange range=\"0.2\" id=\"1\"/>\
         <ModRange range=\"0.9\" id=\"99\"/>\
         </Item><ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/></ItemSet></Items>\
         </PathOfBuilding>",
    )?;

    let meta = item_controls_meta(
        Game::Poe1,
        &state.active_build().ok_or("missing")?.items[0],
        None,
    );
    assert_eq!(meta.rollable_mods.len(), 3);
    assert!(meta.rollable_mods[0].uses_legacy_mod_range);
    assert!(!meta.rollable_mods[1].uses_legacy_mod_range);
    assert!(meta.rollable_mods[2].range_from_value);

    let life_before = eval(&state)?.stat("Life").unwrap_or(0.0);

    // Line 1 uses legacy `<ModRange>`, so it updates `<ModRange id="1">` and preserves id=99.
    state.set_item_mod_range(1, 1, 1.0)?;
    // Line 2 uses text `{range:...}`, so it updates text without adding a legacy entry.
    state.set_item_mod_range(1, 2, 1.0)?;
    // Line 3 uses `value(min-max)`, so it converts to `{range:1}` cleanly.
    state.set_item_mod_range(1, 3, 1.0)?;

    let updated = &state.active_build().ok_or("missing")?.items[0];
    assert_eq!(updated.mod_ranges.len(), 2);
    assert!(
        updated
            .mod_ranges
            .iter()
            .any(|r| r.id == 1 && (r.range - 1.0).abs() < 1e-6)
    );
    assert!(
        updated
            .mod_ranges
            .iter()
            .any(|r| r.id == 99 && (r.range - 0.9).abs() < 1e-6)
    );
    assert!(updated.text.contains("{range:1}+(40-60) to maximum Life"));
    assert!(updated.text.contains("{range:1}+(10-20) to Strength"));

    let life_after = eval(&state)?.stat("Life").unwrap_or(0.0);
    assert!(life_after > life_before);

    // Rejects non-finite, out-of-range, and unknown line IDs.
    assert!(matches!(
        state.set_item_mod_range(1, 1, f64::NAN),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_item_mod_range(1, 1, 1.5),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_item_mod_range(1, 99, 0.5),
        Err(AppError::InvalidInput(_))
    ));

    // Rejects runes on PoE 1 builds.
    assert!(matches!(
        state.set_item_rune(1, 0, None),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn evaluate_carries_poe2_group_spirit_reservations_and_none_for_poe1() -> TestResult {
    let mut poe1 = AppState::new();
    poe1.load_bundle(bundle(Game::Poe1)?);
    poe1.import_build(
        "<PathOfBuilding><Build level=\"20\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    assert_eq!(eval(&poe1)?.group_spirit_reservations, None);

    let mut poe2 = AppState::new();
    poe2.load_bundle(poe2_rune_bundle()?);
    poe2.import_build(
        "<PathOfBuilding2><Build level=\"20\" className=\"Witch\"/>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">\
         <Skill enabled=\"true\" label=\"A\" mainActiveSkill=\"1\"/>\
         <Skill enabled=\"false\" label=\"B\" mainActiveSkill=\"1\"/>\
         </SkillSet></Skills></PathOfBuilding2>",
    )?;
    let out = eval(&poe2)?;
    let spirit = out
        .group_spirit_reservations
        .as_ref()
        .ok_or("missing poe2 spirit")?;
    assert_eq!(spirit.len(), 2);
    assert!(spirit[0].active);
    assert!(!spirit[1].active);
    Ok(())
}

/// The two-rune robe with explicit `Rune:` lines, which need no game data to read.
fn poe2_explicit_runes_xml() -> String {
    POE2_TWO_INFERRED_RUNES_XML.replace(
        "Implicits: 2",
        "Rune: Desert Rune\nRune: Storm Rune\nImplicits: 2",
    )
}

#[test]
fn clearing_an_explicit_rune_without_game_data_keeps_other_runes() -> TestResult {
    let mut state = AppState::new();
    state.import_build(&poe2_explicit_runes_xml())?;

    state.set_item_rune(1, 0, None)?;
    let item = &state.active_build().ok_or("missing")?.items[0];
    assert!(item.text.contains("Rune: None"), "{}", item.text);
    let meta = item_controls_meta(Game::Poe2, item, None);
    assert_eq!(meta.runes, vec![None, Some("Storm Rune".to_owned())]);
    Ok(())
}

#[test]
fn setting_a_named_rune_without_game_data_is_rejected() -> TestResult {
    let mut state = AppState::new();
    state.import_build(&poe2_explicit_runes_xml())?;
    let before = state.active_build().ok_or("missing")?.items[0].text.clone();

    let result = state.set_item_rune(1, 0, Some("Storm Rune".to_owned()));
    assert!(
        matches!(result, Err(AppError::BundleNotLoaded(Game::Poe2))),
        "{result:?}"
    );
    assert_eq!(state.active_build().ok_or("missing")?.items[0].text, before);
    Ok(())
}

#[test]
fn alternate_slots_round_trip_xml_and_text_for_both_games() -> TestResult {
    let selectors = "Alt Variant: 1\nSelected Alt Variant Two: 1\nAlt Variant 3: 1\n\
        Selected Alt Variant 4: 1\nHas Alt Variant Five: true";
    let text = format!(
        "Rarity: UNIQUE\nTest Amulet\nJade Amulet\nVariant: First\nVariant: Second\n\
         Selected Variant: 1\n{selectors}\nImplicits: 0\n{mod_line}",
        mod_line = "{variant:2}+(10-20) to maximum Life"
    );
    for (game, root) in [
        (Game::Poe1, "PathOfBuilding"),
        (Game::Poe2, "PathOfBuilding2"),
    ] {
        let xml = format!(
            "<{root}><Build/><Items><Item id=\"1\" variantAlt2=\"1\" variantAlt4=\"1\">\
             {text}</Item></Items></{root}>"
        );
        let mut state = crate::edit_tests::state_with(&xml)?;
        let original = crate::edit_tests::doc(&state)?.items[0].clone();
        assert_eq!(
            item_controls_meta(game, &original, None).alt_variants.len(),
            5
        );
        assert!(state.set_item_alt_variant(1, 0, 1).is_err());
        assert!(state.set_item_alt_variant(1, 5, 3).is_err());
        assert!(!state.can_undo());
        for slot in 1..=5 {
            state.set_item_alt_variant(1, slot, 2)?;
        }
        let updated = &crate::edit_tests::doc(&state)?.items[0];
        let metadata = item_controls_meta(game, updated, None);
        assert_eq!(metadata.selected_variant, Some(1));
        assert!(
            metadata
                .alt_variants
                .iter()
                .all(|control| control.selected == Some(2))
        );
        assert_eq!(metadata.rollable_mods.len(), 1);
        assert!(updated.text.contains("Alt Variant 3: 2"));
        assert!(updated.text.contains("Selected Alt Variant Five: 2"));
        assert_eq!(
            [
                updated.variant_alt,
                updated.variant_alt2,
                updated.variant_alt3,
                updated.variant_alt4,
                updated.variant_alt5
            ],
            [Some(2); 5]
        );
        let exported = crate::import_build_input(&state.export_build_xml()?)?;
        assert_eq!(exported.items[0], *updated);
        state.undo()?;
        assert_eq!(crate::edit_tests::doc(&state)?.items[0].variant_alt5, None);
        state.redo()?;
        assert_eq!(
            crate::edit_tests::doc(&state)?.items[0].variant_alt5,
            Some(2)
        );
    }
    Ok(())
}

#[test]
fn poe2_base_variant_is_independent_of_primary_and_group_selections() -> TestResult {
    use crate::VariantSlot;
    let text = "Rarity: UNIQUE\nTest Amulet\nJade Amulet\nBase Variant: Jade Amulet\n\
        Base Variant: Gold Amulet\nVariant: First\nVariant: Second\nVariant: Third\nVariant: Fourth\n\
        Version: Current\nVersion: Old\nSelected Version: 1\nSelected Variant Group: 1 = 1\n\
        Selected Variant Group: 2 = 4\nImplicits: 0\n\
        {variant:1}{group:1}{base:1}+(10-20) to maximum Life\n\
        {variant:2}{group:1}{base:2}+(30-40) to maximum Life\n\
        {version:2}{variant:3}{group:1}+(50-60) to maximum Life\n\
        {variant:4}{group:2}+15 to Strength";
    let xml = format!(
        "<PathOfBuilding2><Build/><Items><Item id=\"1\" variant=\"1\">{text}</Item></Items></PathOfBuilding2>"
    );
    let mut state = crate::edit_tests::state_with(&xml)?;
    let original = crate::edit_tests::doc(&state)?.items[0].clone();
    let initial = item_controls_meta(Game::Poe2, &original, None);
    assert_eq!(
        initial.base_variant.ok_or("missing base choices")?.selected,
        Some(1)
    );
    assert!(state.set_item_alt_variant(1, 1, 3).is_err());
    assert!(
        state
            .set_item_variant_slot(1, VariantSlot::Base, 3)
            .is_err()
    );
    state.set_item_variant_slot(1, VariantSlot::Base, 2)?;
    state.set_item_alt_variant(1, 1, 2)?;
    let item = &crate::edit_tests::doc(&state)?.items[0];
    assert_eq!(item.variant, Some(1));
    assert_eq!(item.variant_alt, Some(2));
    assert!(item.text.contains("Selected Base Variant: 2"));
    assert!(item.text.contains("Selected Variant Group: 2 = 4"));
    let meta = item_controls_meta(Game::Poe2, item, None);
    assert_eq!(
        meta.base_variant.ok_or("missing base choices")?.selected,
        Some(2)
    );
    assert_eq!(meta.alt_variants[0].selected, Some(2));
    assert_eq!(meta.rollable_mods[0].text, "+(30-40) to maximum Life");
    state.undo()?;
    state.undo()?;
    assert_eq!(crate::edit_tests::doc(&state)?.items[0], original);
    Ok(())
}
