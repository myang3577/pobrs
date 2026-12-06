//! Tests for structured item affix pool queries and affix application across `PoE` 1 and `PoE` 2.

use pob_core::Game;
use serde_json::{Value, json};

use super::tests::{TestResult, craft_build, life, raw};
use crate::{
    AffixQuery, AffixSource, AffixType, AppError, AppState, ApplyAffixRequest, ItemCraftPatch,
    item_craft_state_with_data,
};

fn poe1_bases() -> Value {
    json!([
        {"name": "Diamond Ring", "base_id": null, "item_type": "Ring", "sub_type": null,
         "socket_limit": null, "tags": ["ring", "default"],
         "influence_tags": {"shaper": "ring_shaper", "elder": "ring_elder"},
         "implicit": "(20-30)% increased Global Critical Strike Chance",
         "req_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null},
        {"name": "Amber Amulet", "base_id": null, "item_type": "Amulet", "sub_type": null,
         "socket_limit": null, "tags": ["amulet", "default"],
         "influence_tags": {"shaper": "amulet_shaper"},
         "implicit": "+(20-30) to Strength",
         "req_level": 5, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null},
        {"name": "Divine Life Flask", "base_id": null, "item_type": "Flask", "sub_type": "Life",
         "socket_limit": null, "tags": ["flask", "life_flask", "default"],
         "implicit": null, "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0,
         "hidden": false, "weapon": null, "armour": null,
         "flask": {"life": 2400, "mana": 0, "duration": 3.5, "charges_used": 15,
                   "charges_max": 45, "buff": []},
         "charm": null, "tincture": null},
        {"name": "Crimson Jewel", "base_id": null, "item_type": "Jewel", "sub_type": null,
         "socket_limit": null, "tags": ["jewel", "strjewel", "default"],
         "implicit": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
         "hidden": false, "weapon": null, "armour": null, "flask": null, "charm": null,
         "tincture": null}
    ])
}

fn poe1_affixes() -> Value {
    json!([
        {"id": "IncreasedLife1", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Hale", "lines": ["+(10-19) to maximum Life"], "level": 1,
         "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["ring", "amulet", "default"], "weight_vals": [1000, 1000, 0]},
        {"id": "IncreasedLife8", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Virile", "lines": ["+(70-79) to maximum Life"], "level": 54,
         "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["ring", "amulet", "default"], "weight_vals": [1000, 1000, 0]},
        {"id": "HybridLifeMana", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Bountiful",
         "lines": ["+(20-30) to maximum Life", "+(15-25) to maximum Mana"], "level": 44,
         "group": "HybridLifeMana", "mod_tags": ["resource", "life", "mana"],
         "weight_keys": ["ring", "default"], "weight_vals": [500, 0]},
        {"id": "Strength2", "affix_type": "suffix", "source": "explicit",
         "affix_name": "of the Wrestler", "lines": ["+(13-17) to Strength"], "level": 11,
         "group": "Strength", "mod_tags": ["attribute"],
         "weight_keys": ["amulet", "ring", "default"], "weight_vals": [0, 1000, 500]},
        {"id": "ShaperSpellLife", "affix_type": "suffix", "source": "explicit",
         "affix_name": "of Shaping", "lines": ["Gain (15-20) Life per Enemy Hit with Spells"],
         "level": 75, "group": "ShaperSpellLife", "mod_tags": ["influence_mod", "life"],
         "weight_keys": ["ring_shaper", "default"], "weight_vals": [400, 0]},
        {"id": "master_1", "affix_type": "prefix", "source": "master",
         "affix_name": "Upgraded", "lines": ["+(45-55) to maximum Life"], "level": 50,
         "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": [], "weight_vals": [], "allowed_types": ["Ring", "Amulet"]},
        {"id": "FlaskExtraCharges1", "affix_type": "prefix", "source": "flask",
         "affix_name": "Ample", "lines": ["+(10-15) to Maximum Charges"], "level": 2,
         "group": "FlaskExtraCharges", "mod_tags": ["flask"],
         "weight_keys": ["default"], "weight_vals": [600]}
    ])
}

fn load_affix_data(state: &mut AppState, game: Game, bases: Value, affixes: Value) -> TestResult {
    let mut bundle = state.bundle(game).cloned().ok_or("missing bundle")?;
    let mut raw_bundle = serde_json::to_value(&bundle.data)?;
    raw_bundle["bases"] = bases;
    raw_bundle["item_affixes"] = affixes;
    bundle.data = serde_json::from_value(raw_bundle)?;
    state.load_bundle(bundle);
    Ok(())
}

#[test]
fn affix_pool_respects_first_match_weights_influences_bench_and_occupancy() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nItem Level: 84\nImplicits: 0\n\
         +74 to maximum Life",
    )?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;

    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.base_name, "Diamond Ring");
    assert_eq!(pool.item_level, Some(84));
    assert_eq!((pool.prefix_count, pool.suffix_count), (1, 0));
    assert_eq!((pool.max_prefixes, pool.max_suffixes), (3, 3));
    assert_eq!(pool.active_groups, vec!["IncreasedLife".to_owned()]);
    // Flask mods and Shaper influence mods are excluded on a non-influenced Ring.
    assert!(pool.groups.iter().all(|g| g.source != AffixSource::Flask));
    assert!(pool.groups.iter().all(|g| g.group != "ShaperSpellLife"));
    // Explicit + Master bench crafts are both returned.
    assert!(pool.groups.iter().any(|g| g.source == AffixSource::Master));
    // Tiers within IncreasedLife are sorted highest level first.
    let life_group = pool
        .groups
        .iter()
        .find(|g| g.group == "IncreasedLife" && g.source == AffixSource::Explicit)
        .ok_or("missing explicit IncreasedLife group")?;
    let tier_ids: Vec<&str> = life_group.tiers.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(tier_ids, vec!["IncreasedLife8", "IncreasedLife1"]);

    // Adding Shaper influence unlocks ring_shaper affixes.
    state.update_item_craft(
        1,
        ItemCraftPatch {
            influences: Some(vec!["Shaper".to_owned()]),
            ..ItemCraftPatch::default()
        },
    )?;
    let shaper_pool = state.available_item_affixes(
        1,
        &AffixQuery {
            search: Some("shaping".to_owned()),
            ..AffixQuery::default()
        },
    )?;
    assert_eq!(shaper_pool.groups.len(), 1);
    assert_eq!(shaper_pool.groups[0].group, "ShaperSpellLife");

    // First-match zero weight prevents rolling Strength2 on an Amulet even when default=500.
    state.update_item_craft(
        1,
        ItemCraftPatch {
            base_name: Some("Amber Amulet".to_owned()),
            ..ItemCraftPatch::default()
        },
    )?;
    let amulet_pool = state.available_item_affixes(
        1,
        &AffixQuery {
            affix_type: Some(AffixType::Suffix),
            ..AffixQuery::default()
        },
    )?;
    assert!(amulet_pool.groups.iter().all(|g| g.group != "Strength"));
    Ok(())
}

#[test]
fn affix_query_filters_by_level_source_search_and_limit() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: RARE\nLoop\nDiamond Ring\nImplicits: 0")?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;

    let low_level = state.available_item_affixes(
        1,
        &AffixQuery {
            max_level: Some(20),
            source: Some(AffixSource::Explicit),
            ..AffixQuery::default()
        },
    )?;
    assert!(
        low_level
            .groups
            .iter()
            .flat_map(|g| &g.tiers)
            .all(|t| t.level <= 20)
    );
    let limited = state.available_item_affixes(
        1,
        &AffixQuery {
            limit: Some(1),
            ..AffixQuery::default()
        },
    )?;
    assert_eq!(limited.groups.len(), 1);
    assert!(limited.truncated);
    assert!(limited.total_groups > 1);
    Ok(())
}

fn poe1_craft_state(state: &AppState) -> Result<crate::ItemCraftState, Box<dyn std::error::Error>> {
    let data = &state.bundle(Game::Poe1).ok_or("missing bundle")?.data;
    Ok(item_craft_state_with_data(
        Game::Poe1,
        raw(state)?,
        Some(data),
    ))
}

#[test]
fn apply_affix_promotes_normal_handles_multiline_master_replace_and_undo() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: NORMAL\nDiamond Ring\nImplicits: 0")?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    let base_life = life(&state)?;

    // Applying a multi-line explicit affix promotes NORMAL -> RARE and adds all lines cleanly.
    state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "HybridLifeMana".to_owned(),
            tag: None,
            replace_mod_index: None,
        },
    )?;
    let craft = poe1_craft_state(&state)?;
    assert_eq!(craft.rarity, "RARE");
    assert_eq!(craft.mods.len(), 2);
    assert!(craft.mods.iter().all(|m| m.tag == "explicit"));
    assert!(life(&state)? > base_life);

    // Master bench affix defaults to crafted tag and supports replacing a line index.
    state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "master_1".to_owned(),
            tag: None,
            replace_mod_index: Some(0),
        },
    )?;
    let craft = poe1_craft_state(&state)?;
    assert!(
        craft
            .mods
            .iter()
            .any(|m| m.tag == "crafted" && m.text.contains("+(45-55) to maximum Life"))
    );

    // Single undo reverts the master replacement; second undo reverts NORMAL -> RARE promotion.
    state.undo()?;
    state.undo()?;
    assert!(raw(&state)?.text.contains("Rarity: NORMAL"));

    // Rejects unknown affix or mismatched source (flask mod on ring).
    assert!(matches!(
        state.apply_item_affix(
            1,
            &ApplyAffixRequest {
                affix_id: "FlaskExtraCharges1".to_owned(),
                ..ApplyAffixRequest::default()
            }
        ),
        Err(AppError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn apply_affix_promotes_normal_flask_to_magic_and_supports_poe2_charms() -> TestResult {
    let mut poe1 = craft_build(
        Game::Poe1,
        "Rarity: NORMAL\nDivine Life Flask\nImplicits: 0",
    )?;
    load_affix_data(&mut poe1, Game::Poe1, poe1_bases(), poe1_affixes())?;
    poe1.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "FlaskExtraCharges1".to_owned(),
            ..ApplyAffixRequest::default()
        },
    )?;
    assert!(raw(&poe1)?.text.contains("Rarity: MAGIC"));

    let mut poe2 = craft_build(Game::Poe2, "Rarity: NORMAL\nRuby Charm\nImplicits: 0")?;
    load_affix_data(
        &mut poe2,
        Game::Poe2,
        json!([
            {"name": "Ruby Charm", "base_id": null, "item_type": "Charm", "sub_type": null,
             "socket_limit": null, "tags": ["default", "flask", "utility_flask"],
             "implicit": null, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
             "hidden": false, "weapon": null, "armour": null, "flask": null,
             "charm": {"life": 0, "mana": 0, "duration": 3.0, "charges_used": 20,
                       "charges_max": 40, "buff": []},
             "tincture": null}
        ]),
        json!([
            {"id": "FlaskChargesAdded1", "affix_type": "suffix", "source": "flask",
             "affix_name": "of the Constant", "lines": ["(23-30)% increased Charges gained"],
             "level": 1, "group": "FlaskIncreasedChargesAdded", "mod_tags": ["flask"],
             "weight_keys": ["default"], "weight_vals": [1]},
            {"id": "charm:FlaskChargesAdded1", "affix_type": "suffix", "source": "charm",
             "affix_name": "of the Constant", "lines": ["(23-30)% increased Charges gained"],
             "level": 1, "group": "FlaskIncreasedChargesAdded", "mod_tags": ["flask"],
             "weight_keys": ["default"], "weight_vals": [1]}
        ]),
    )?;
    let pool = poe2.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.groups.len(), 1);
    assert_eq!(pool.groups[0].source, AffixSource::Charm);
    assert_eq!(pool.groups[0].tiers[0].id, "charm:FlaskChargesAdded1");

    poe2.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "charm:FlaskChargesAdded1".to_owned(),
            tag: Some("fractured".to_owned()),
            replace_mod_index: None,
        },
    )?;
    let text = &raw(&poe2)?.text;
    assert!(text.contains("Rarity: MAGIC"));
    assert!(text.contains("{fractured}(23-30)% increased Charges gained"));
    Ok(())
}
