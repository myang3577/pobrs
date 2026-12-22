//! Tests for structured item affix pool queries and affix application across `PoE` 1 and `PoE` 2.

use pob_core::Game;
use serde_json::{Value, json};

use super::{TestResult, craft_build, life, raw};
use crate::{
    AffixQuery, AffixSource, AffixType, ApplyAffixRequest, BuildError, BuildState, ItemCraftPatch,
    item_craft_state_with_data,
};

pub(in crate::build_state::items::craft) fn poe1_bases() -> Value {
    json!([
        {"implicit_mod_types": [], "name": "Diamond Ring", "base_id": null, "item_type": "Ring", "sub_type": null,
         "socket_limit": null, "tags": ["ring", "default"],
         "influence_tags": {"shaper": "ring_shaper", "elder": "ring_elder"},
         "implicit": "(20-30)% increased Global Critical Strike Chance",
         "req_level": 20, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null},
        {"implicit_mod_types": [], "name": "Amber Amulet", "base_id": null, "item_type": "Amulet", "sub_type": null,
         "socket_limit": null, "tags": ["amulet", "default"],
         "influence_tags": {"shaper": "amulet_shaper"},
         "implicit": "+(20-30) to Strength",
         "req_level": 5, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null},
        {"implicit_mod_types": [], "name": "Divine Life Flask", "base_id": null, "item_type": "Flask", "sub_type": "Life",
         "socket_limit": null, "tags": ["flask", "life_flask", "default"],
         "implicit": null, "req_level": 60, "req_str": 0, "req_dex": 0, "req_int": 0,
         "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null,
         "flask": {"life": 2400, "mana": 0, "duration": 3.5, "charges_used": 15,
                   "charges_max": 45, "buff": []},
         "charm": null, "tincture": null},
        {"implicit_mod_types": [], "name": "Crimson Jewel", "base_id": null, "item_type": "Jewel", "sub_type": null,
         "socket_limit": null, "tags": ["jewel", "strjewel", "default"],
         "implicit": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
         "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null, "charm": null,
         "tincture": null}
    ])
}

pub(in crate::build_state::items::craft) fn poe1_affixes() -> Value {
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

pub(in crate::build_state::items::craft) fn load_affix_data(
    state: &mut BuildState,
    game: Game,
    bases: Value,
    affixes: Value,
) -> TestResult {
    let mut game_data = state.game_data(game).cloned().ok_or("missing game data")?;
    let mut raw_bundle = serde_json::to_value(&game_data.data)?;
    raw_bundle["bases"] = bases;
    raw_bundle["item_affixes"] = affixes;
    game_data.data = serde_json::from_value(raw_bundle)?;
    state.load_game_data(game_data);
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
    let mut amulet = craft_build(
        Game::Poe1,
        "Rarity: RARE\nAmber Beads\nAmber Amulet\nImplicits: 0",
    )?;
    load_affix_data(&mut amulet, Game::Poe1, poe1_bases(), poe1_affixes())?;
    let amulet_pool = amulet.available_item_affixes(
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
fn affix_query_limits_groups_to_200() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: RARE\nLoop\nDiamond Ring\nImplicits: 0")?;
    let affixes: Vec<Value> = (0..201)
        .map(|index| {
            json!({
                "id": format!("Life{index}"), "affix_type": "prefix", "source": "explicit",
                "affix_name": "Hale", "lines": ["+10 to maximum Life"], "level": 1,
                "group": format!("Life{index}"), "mod_tags": ["life"],
                "weight_keys": ["ring", "default"], "weight_vals": [1000, 0]
            })
        })
        .collect();
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), json!(affixes))?;
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.groups.len(), 200);
    assert_eq!(pool.total_groups, 201);
    assert!(pool.truncated);
    Ok(())
}

pub(in crate::build_state::items::craft) fn apply_id(
    state: &mut BuildState,
    affix_id: &str,
) -> Result<(), BuildError> {
    state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: affix_id.to_owned(),
            ..ApplyAffixRequest::default()
        },
    )
}

fn poe1_craft_state(
    state: &BuildState,
) -> Result<crate::ItemCraftState, Box<dyn std::error::Error>> {
    let game_data = state.game_data(Game::Poe1).ok_or("missing game data")?;
    Ok(item_craft_state_with_data(
        Game::Poe1,
        raw(state)?,
        Some(game_data),
    ))
}

#[test]
fn apply_affix_promotes_normal_handles_multiline_master_and_undo() -> TestResult {
    let mut state = craft_build(Game::Poe1, "Rarity: NORMAL\nDiamond Ring\nImplicits: 0")?;
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), poe1_affixes())?;
    let base_life = life(&state)?;

    // Applying a multi-line explicit affix promotes NORMAL -> RARE and adds all lines cleanly.
    apply_id(&mut state, "HybridLifeMana")?;
    let craft = poe1_craft_state(&state)?;
    assert_eq!(craft.rarity, "RARE");
    assert_eq!(craft.mods.len(), 2);
    assert!(craft.mods.iter().all(|m| m.tag == "explicit"));
    assert!(life(&state)? > base_life);

    // Master bench affix defaults to crafted tag.
    state.apply_item_affix(
        1,
        &ApplyAffixRequest {
            affix_id: "master_1".to_owned(),
            tag: None,
        },
    )?;
    let craft = poe1_craft_state(&state)?;
    assert!(
        craft
            .mods
            .iter()
            .any(|m| m.tag == "crafted" && m.text.contains("+(45-55) to maximum Life"))
    );

    // Single undo reverts the master affix; second undo reverts NORMAL -> RARE promotion.
    state.undo()?;
    state.undo()?;
    assert!(raw(&state)?.text.contains("Rarity: NORMAL"));

    // Rejects unknown affix or mismatched source (flask mod on ring).
    assert!(matches!(
        apply_id(&mut state, "FlaskExtraCharges1"),
        Err(BuildError::InvalidInput(_))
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
    apply_id(&mut poe1, "FlaskExtraCharges1")?;
    assert!(raw(&poe1)?.text.contains("Rarity: MAGIC"));

    let mut poe2 = craft_build(Game::Poe2, "Rarity: NORMAL\nRuby Charm\nImplicits: 0")?;
    load_affix_data(
        &mut poe2,
        Game::Poe2,
        json!([
            {"implicit_mod_types": [], "name": "Ruby Charm", "base_id": null, "item_type": "Charm", "sub_type": null,
             "socket_limit": null, "tags": ["default", "flask", "utility_flask"],
             "implicit": null, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
             "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null,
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
        },
    )?;
    let text = &raw(&poe2)?.text;
    assert!(text.contains("Rarity: MAGIC"));
    assert!(text.contains("{fractured}(23-30)% increased Charges gained"));
    Ok(())
}

#[test]
fn affix_pool_supports_elevated_maven_mods_and_poe1_flask_master_crafts() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Loop\nDiamond Ring\nItem Level: 86\nImplicits: 0",
    )?;
    let mut affixes = poe1_affixes();
    let list = affixes.as_array_mut().ok_or("affixes array")?;
    list.push(json!({
        "id": "ElevatedShaperPrefix", "affix_type": "prefix", "source": "explicit",
        "affix_name": "Elevated Shaper's",
        "lines": ["+1 to Level of Socketed Skill Gems"], "level": 90,
        "group": "ElevatedSkillGem", "mod_tags": ["influence_mod", "gem"],
        "weight_keys": ["ring_shaper", "default"], "weight_vals": [0, 0]
    }));
    list.push(json!({
        "id": "ElevatedShaperSuffix", "affix_type": "suffix", "source": "explicit",
        "affix_name": "of Elevated Shaping",
        "lines": ["+(1.6-2)% to Spell Critical Strike Chance"], "level": 94,
        "group": "ElevatedSpellCrit", "mod_tags": ["influence_mod", "critical"],
        "weight_keys": ["ring_shaper", "default"], "weight_vals": [0, 0]
    }));
    list.push(json!({
        "id": "master_flask_1", "affix_type": "suffix", "source": "master",
        "affix_name": "of Crafting", "lines": ["(15-20)% increased Charge Recovery"], "level": 20,
        "group": "FlaskChargeRecovery", "mod_tags": ["flask"],
        "weight_keys": [], "weight_vals": [], "allowed_types": ["Flask"]
    }));
    load_affix_data(&mut state, Game::Poe1, poe1_bases(), affixes.clone())?;

    // Elevated Shaper mods are absent without Shaper influence or with Elder influence.
    let uninfluenced = state.available_item_affixes(1, &AffixQuery::default())?;
    assert!(
        uninfluenced
            .groups
            .iter()
            .all(|g| !g.group.starts_with("Elevated"))
    );
    state.update_item_craft(
        1,
        ItemCraftPatch {
            influences: Some(vec!["Elder".to_owned()]),
            ..ItemCraftPatch::default()
        },
    )?;
    let elder = state.available_item_affixes(1, &AffixQuery::default())?;
    assert!(
        elder
            .groups
            .iter()
            .all(|g| !g.group.starts_with("Elevated"))
    );

    // Adding Shaper influence grants weight 1000 to both Elevated prefix and Elevated suffix.
    state.update_item_craft(
        1,
        ItemCraftPatch {
            influences: Some(vec!["Shaper".to_owned()]),
            ..ItemCraftPatch::default()
        },
    )?;
    let shaper = state.available_item_affixes(1, &AffixQuery::default())?;
    for id in ["ElevatedShaperPrefix", "ElevatedShaperSuffix"] {
        let tier = shaper
            .groups
            .iter()
            .flat_map(|g| &g.tiers)
            .find(|t| t.id == id)
            .ok_or("missing elevated tier on Shaper item")?;
        assert_eq!(tier.weight, 1000);
    }
    apply_id(&mut state, "ElevatedShaperSuffix")?;

    // PoE 1 Flask exposes and applies Master bench crafts matching allowed_types ["Flask"].
    let mut flask = craft_build(Game::Poe1, "Rarity: MAGIC\nDivine Life Flask\nImplicits: 0")?;
    load_affix_data(&mut flask, Game::Poe1, poe1_bases(), affixes)?;
    let flask_pool = flask.available_item_affixes(
        1,
        &AffixQuery {
            source: Some(AffixSource::Master),
            ..AffixQuery::default()
        },
    )?;
    assert_eq!(flask_pool.groups.len(), 1);
    assert_eq!(flask_pool.groups[0].tiers[0].id, "master_flask_1");
    apply_id(&mut flask, "master_flask_1")?;
    assert!(
        raw(&flask)?
            .text
            .contains("{crafted}(15-20)% increased Charge Recovery")
    );
    Ok(())
}

#[test]
fn analyze_existing_mods_matches_hybrid_only_when_all_lines_are_present() -> TestResult {
    let bases = json!([
        {"implicit_mod_types": [], "name": "Saintly Chainmail", "base_id": null, "item_type": "Body Armour",
         "sub_type": "Armour/Energy Shield", "socket_limit": 6,
         "tags": ["str_int_armour", "body_armour", "armour", "default"],
         "implicit": null, "req_level": 70, "req_str": 99, "req_dex": 0, "req_int": 115,
         "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null, "charm": null,
         "tincture": null}
    ]);
    // Place the 2-line hybrid BEFORE the single-line ES affix in data order.
    let affixes = json!([
        {"id": "LocalBaseArmourAndEnergyShield1", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Banded",
         "lines": ["+(10-20) to Armour", "+(10-20) to maximum Energy Shield"], "level": 1,
         "group": "LocalBaseArmourAndEnergyShield", "mod_tags": ["defences"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "LocalEnergyShield1", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Shining", "lines": ["+(25-35) to maximum Energy Shield"], "level": 1,
         "group": "LocalEnergyShield", "mod_tags": ["defences", "energy_shield"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]}
    ]);

    // Single ES line must resolve to LocalEnergyShield, not the earlier hybrid group.
    let mut single_es = craft_build(
        Game::Poe1,
        "Rarity: RARE\nTest Vest\nSaintly Chainmail\nImplicits: 0\n+30 to maximum Energy Shield",
    )?;
    load_affix_data(&mut single_es, Game::Poe1, bases.clone(), affixes.clone())?;
    let pool = single_es.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.prefix_count, 1);
    assert_eq!(pool.active_groups, vec!["LocalEnergyShield".to_owned()]);

    // Actual 2-line hybrid + separate single ES line resolves to both groups (2 prefixes).
    let mut hybrid_and_es = craft_build(
        Game::Poe1,
        "Rarity: RARE\nTest Vest\nSaintly Chainmail\nImplicits: 0\n\
         +15 to Armour\n+18 to maximum Energy Shield\n+30 to maximum Energy Shield",
    )?;
    load_affix_data(&mut hybrid_and_es, Game::Poe1, bases, affixes)?;
    let pool = hybrid_and_es.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(pool.prefix_count, 2);
    assert_eq!(
        pool.active_groups,
        vec![
            "LocalBaseArmourAndEnergyShield".to_owned(),
            "LocalEnergyShield".to_owned()
        ]
    );
    Ok(())
}

#[test]
fn apply_affix_rejects_unknown_base_duplicate_groups_and_full_slots() -> TestResult {
    // Unknown base item is rejected rather than bypassing spawn validation.
    let mut unknown = craft_build(
        Game::Poe1,
        "Rarity: RARE\nMystery\nNonexistent Base\nImplicits: 0",
    )?;
    load_affix_data(&mut unknown, Game::Poe1, poe1_bases(), poe1_affixes())?;
    assert!(matches!(
        apply_id(&mut unknown, "IncreasedLife1"),
        Err(BuildError::InvalidInput(_))
    ));

    // Duplicate group is rejected on Rare.
    let mut rare = craft_build(
        Game::Poe1,
        "Rarity: RARE\nLoop\nDiamond Ring\nImplicits: 0\n+15 to maximum Life",
    )?;
    load_affix_data(&mut rare, Game::Poe1, poe1_bases(), poe1_affixes())?;
    assert!(matches!(
        apply_id(&mut rare, "IncreasedLife8"),
        Err(BuildError::InvalidInput(_))
    ));
    // Second prefix on a MAGIC item is rejected by the 1P/1S slot limit.
    let mut magic = craft_build(
        Game::Poe1,
        "Rarity: MAGIC\nHale Diamond Ring\nImplicits: 0\n+15 to maximum Life",
    )?;
    load_affix_data(&mut magic, Game::Poe1, poe1_bases(), poe1_affixes())?;
    assert!(matches!(
        apply_id(&mut magic, "HybridLifeMana"),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn apply_affix_writes_poe2_timelost_radius_prefix() -> TestResult {
    let mut poe2 = craft_build(Game::Poe2, "Rarity: MAGIC\nTime-Lost Ruby\nImplicits: 0")?;
    load_affix_data(
        &mut poe2,
        Game::Poe2,
        json!([
            {"implicit_mod_types": [], "name": "Time-Lost Ruby", "base_id": null, "item_type": "Jewel", "sub_type": null,
             "socket_limit": null, "tags": ["default", "jewel", "str_radius_jewel", "radius_jewel"],
             "implicit": null, "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
             "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null, "charm": null,
             "tincture": null}
        ]),
        json!([
            {"id": "JewelRadiusArmour", "affix_type": "prefix", "source": "jewel",
             "affix_name": "Armoured",
             "lines": ["Small Passive Skills in Radius also grant (2-3)% increased Armour"],
             "level": 1, "group": "GlobalPhysicalDamageReductionRatingPercent",
             "mod_tags": ["defences", "armour"],
             "weight_keys": ["str_radius_jewel", "jewel"], "weight_vals": [1, 0]}
        ]),
    )?;
    apply_id(&mut poe2, "JewelRadiusArmour")?;
    assert!(
        raw(&poe2)?
            .text
            .contains("Small Passive Skills in Radius also grant (2-3)% increased Armour")
    );
    Ok(())
}
