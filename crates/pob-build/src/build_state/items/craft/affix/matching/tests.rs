//! Regression tests for numeric-bound affix matching, advanced copy headers, and Abyss jewel caps.

use pob_core::Game;
use serde_json::{Value, json};

use crate::build_state::items::craft::tests::affix::{apply_id, load_affix_data};
use crate::build_state::items::craft::tests::{TestResult, craft_build};
use crate::{AffixQuery, BuildError};

fn sacrificial_garb_bases() -> Value {
    json!([
        {"implicit_mod_types": [], "name": "Sacrificial Garb", "base_id": null, "item_type": "Body Armour",
         "sub_type": "Armour/Evasion/Energy Shield", "socket_limit": 6,
         "tags": ["str_dex_int_armour", "str_int_armour", "body_armour", "armour", "default"],
         "implicit": "+1 to Level of all Vaal Skill Gems",
         "req_level": 72, "req_str": 66, "req_dex": 66, "req_int": 66, "hidden": false, "granted_skills_have_no_reservation": false,
         "weapon": null, "armour": null, "flask": null, "charm": null, "tincture": null}
    ])
}

fn sacrificial_garb_affixes() -> Value {
    json!([
        {"id": "LocalBaseArmourAndEnergyShield5", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Banded",
         "lines": ["+(200-375) to Armour", "+(50-80) to maximum Energy Shield"], "level": 78,
         "group": "LocalBaseArmourAndEnergyShield", "mod_tags": ["defences"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "LocalBaseArmour9", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Carapace", "lines": ["+(301-400) to Armour"], "level": 80,
         "group": "LocalBaseArmour", "mod_tags": ["defences", "armour"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "LocalBaseArmour6", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Plated", "lines": ["+(200-300) to Armour"], "level": 60,
         "group": "LocalBaseArmour", "mod_tags": ["defences", "armour"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "LocalBaseEnergyShield9", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Blazing", "lines": ["+(81-100) to maximum Energy Shield"], "level": 80,
         "group": "LocalBaseEnergyShield", "mod_tags": ["defences", "energy_shield"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "LocalBaseEnergyShield6", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Glimmering", "lines": ["+(50-75) to maximum Energy Shield"], "level": 60,
         "group": "LocalBaseEnergyShield", "mod_tags": ["defences", "energy_shield"],
         "weight_keys": ["str_int_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "IncreasedLife11", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Prime", "lines": ["+(130-149) to maximum Life"], "level": 82,
         "group": "IncreasedLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["body_armour", "default"], "weight_vals": [1000, 0]},
        {"id": "IncreasedMana5", "affix_type": "prefix", "source": "explicit",
         "affix_name": "Azure", "lines": ["+(45-54) to maximum Mana"], "level": 40,
         "group": "IncreasedMana", "mod_tags": ["resource", "mana"],
         "weight_keys": ["body_armour", "default"], "weight_vals": [1000, 0]}
    ])
}

fn assert_full_three_prefix_garb(state: &mut crate::BuildState) -> TestResult {
    let pool = state.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!((pool.prefix_count, pool.max_prefixes), (3, 3));
    assert_eq!(
        pool.active_groups,
        vec![
            "LocalBaseArmour".to_owned(),
            "LocalBaseEnergyShield".to_owned(),
            "IncreasedLife".to_owned(),
        ]
    );
    let err = apply_id(state, "IncreasedMana5");
    assert!(matches!(err, Err(BuildError::InvalidInput(msg)) if msg.contains("3/3 prefixes")));
    Ok(())
}

#[test]
fn plain_text_high_rolls_are_not_merged_into_lower_capped_hybrid() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nDoom Shell\nSacrificial Garb\nItem Level: 86\nImplicits: 0\n\
         +400 to Armour\n+100 to maximum Energy Shield\n+140 to maximum Life",
    )?;
    load_affix_data(
        &mut state,
        Game::Poe1,
        sacrificial_garb_bases(),
        sacrificial_garb_affixes(),
    )?;
    assert_full_three_prefix_garb(&mut state)
}

#[test]
fn advanced_copy_respects_value_ranges_and_header_boundaries() -> TestResult {
    // Three separate advanced-copy prefixes with value(min-max) notation report 3/3 prefixes.
    let mut full = craft_build(
        Game::Poe1,
        "Item Class: Body Armours\nRarity: RARE\nDoom Shell\nSacrificial Garb\n\
         --------\nItem Level: 86\n--------\n\
         { Prefix Modifier \"Carapace\" (Tier: 1) — Defences, Armour }\n\
         +400(301-400) to Armour\n\
         { Prefix Modifier \"Blazing\" (Tier: 1) — Defences, Energy Shield }\n\
         +100(81-100) to maximum Energy Shield\n\
         { Prefix Modifier \"Prime\" (Tier: 1) — Life }\n\
         +140(130-149) to maximum Life",
    )?;
    load_affix_data(
        &mut full,
        Game::Poe1,
        sacrificial_garb_bases(),
        sacrificial_garb_affixes(),
    )?;
    assert_full_three_prefix_garb(&mut full)?;

    // Separate headers with rolls that would fit the hybrid must stay 2 distinct prefixes.
    let mut separate_low = craft_build(
        Game::Poe1,
        "Item Class: Body Armours\nRarity: RARE\nLow Shell\nSacrificial Garb\n\
         --------\nItem Level: 86\n--------\n\
         { Prefix Modifier \"Plated\" (Tier: 4) — Defences, Armour }\n\
         +250(200-300) to Armour\n\
         { Prefix Modifier \"Glimmering\" (Tier: 4) — Defences, Energy Shield }\n\
         +60(50-75) to maximum Energy Shield",
    )?;
    load_affix_data(
        &mut separate_low,
        Game::Poe1,
        sacrificial_garb_bases(),
        sacrificial_garb_affixes(),
    )?;
    let sep_pool = separate_low.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(sep_pool.prefix_count, 2);
    assert_eq!(
        sep_pool.active_groups,
        vec![
            "LocalBaseArmour".to_owned(),
            "LocalBaseEnergyShield".to_owned(),
        ]
    );

    // One shared hybrid header with 2 lines counts as 1 prefix.
    let mut hybrid = craft_build(
        Game::Poe1,
        "Item Class: Body Armours\nRarity: RARE\nHybrid Shell\nSacrificial Garb\n\
         --------\nItem Level: 86\n--------\n\
         { Prefix Modifier \"Banded\" (Tier: 1) — Defences, Armour, Energy Shield }\n\
         +250(200-375) to Armour\n\
         +65(50-80) to maximum Energy Shield",
    )?;
    load_affix_data(
        &mut hybrid,
        Game::Poe1,
        sacrificial_garb_bases(),
        sacrificial_garb_affixes(),
    )?;
    let hybrid_pool = hybrid.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(hybrid_pool.prefix_count, 1);
    assert_eq!(
        hybrid_pool.active_groups,
        vec!["LocalBaseArmourAndEnergyShield".to_owned()]
    );
    Ok(())
}

#[test]
fn corrupted_rare_poe1_abyss_jewel_allows_three_prefixes_and_three_suffixes() -> TestResult {
    let bases = json!([
        {"implicit_mod_types": [], "name": "Searching Eye Jewel", "base_id": null, "item_type": "Jewel",
         "sub_type": "Abyss", "socket_limit": null,
         "tags": ["abyss_jewel", "abyss_jewel_ranged", "default"],
         "implicit": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
         "hidden": false, "granted_skills_have_no_reservation": false, "weapon": null, "armour": null, "flask": null, "charm": null,
         "tincture": null}
    ]);
    let affixes = json!([
        {"id": "AbyssJewelAddedLife4", "affix_type": "prefix", "source": "abyss_jewel",
         "affix_name": "Stalwart", "lines": ["+(36-40) to maximum Life"], "level": 68,
         "group": "AbyssAddedLife", "mod_tags": ["resource", "life"],
         "weight_keys": ["abyss_jewel", "default"], "weight_vals": [500, 0]},
        {"id": "AbyssJewelAddedEnergyShield4", "affix_type": "prefix", "source": "abyss_jewel",
         "affix_name": "Resplendent", "lines": ["+(36-40) to maximum Energy Shield"], "level": 68,
         "group": "AbyssAddedEnergyShield", "mod_tags": ["defences", "energy_shield"],
         "weight_keys": ["abyss_jewel", "default"], "weight_vals": [500, 0]},
        {"id": "AbyssJewelAddedMana4", "affix_type": "prefix", "source": "abyss_jewel",
         "affix_name": "Dazzling", "lines": ["+(36-40) to maximum Mana"], "level": 68,
         "group": "AbyssAddedMana", "mod_tags": ["resource", "mana"],
         "weight_keys": ["abyss_jewel", "default"], "weight_vals": [500, 0]},
        {"id": "AbyssJewelAddedArmour4", "affix_type": "prefix", "source": "abyss_jewel",
         "affix_name": "Armoured", "lines": ["+(150-200) to Armour"], "level": 68,
         "group": "AbyssAddedArmour", "mod_tags": ["defences", "armour"],
         "weight_keys": ["abyss_jewel", "default"], "weight_vals": [500, 0]}
    ]);

    // Uncorrupted rare Abyss jewel keeps the standard 2/2 limit.
    let mut clean = craft_build(
        Game::Poe1,
        "Rarity: RARE\nClean Eye\nSearching Eye Jewel\nImplicits: 0\n\
         +40 to maximum Life\n+40 to maximum Energy Shield",
    )?;
    load_affix_data(&mut clean, Game::Poe1, bases.clone(), affixes.clone())?;
    let clean_pool = clean.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!((clean_pool.max_prefixes, clean_pool.max_suffixes), (2, 2));
    assert!(matches!(
        apply_id(&mut clean, "AbyssJewelAddedMana4"),
        Err(BuildError::InvalidInput(msg)) if msg.contains("2/2 prefixes")
    ));

    // Corrupted rare PoE 1 Abyss jewel allows 3 prefixes and 3 suffixes (6 total).
    let mut corrupted = craft_build(
        Game::Poe1,
        "Rarity: RARE\nVaal Eye\nSearching Eye Jewel\nImplicits: 0\n\
         +40 to maximum Life\n+40 to maximum Energy Shield\nCorrupted",
    )?;
    load_affix_data(&mut corrupted, Game::Poe1, bases, affixes)?;
    let corrupted_pool = corrupted.available_item_affixes(1, &AffixQuery::default())?;
    assert_eq!(
        (corrupted_pool.max_prefixes, corrupted_pool.max_suffixes),
        (3, 3)
    );
    apply_id(&mut corrupted, "AbyssJewelAddedMana4")?;
    assert!(matches!(
        apply_id(&mut corrupted, "AbyssJewelAddedArmour4"),
        Err(BuildError::InvalidInput(msg)) if msg.contains("3/3 prefixes")
    ));
    Ok(())
}
