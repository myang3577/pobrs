//! Test data that the tests of several crates share.

mod cluster_jewels;
mod desktop_files;
mod desktop_tree;
mod item_bases;
mod keywords;
mod shipped;

pub use cluster_jewels::{cluster_jewel, poe1_cluster_tables};
pub use desktop_files::{DesktopFixture, desktop_game_data, write_desktop_asset};
pub use desktop_tree::{desktop_mastery_tree, desktop_tree};
pub use item_bases::item_base;
pub use keywords::keywords;
pub use shipped::{
    shipped_bundle, shipped_parser_inputs, shipped_tree_names, synthetic_skill_bundle,
    workspace_data_dir,
};

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pob_core::Game;
use pob_data_gen::constants::{GameConstants, Poe1Constants, Poe2Constants};
use pob_data_gen::display::DisplayData;
use pob_data_gen::game_data::TimelessLuts;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Returns the JSON of all constants that the engine of `game` reads. The values are those of
/// upstream, but the monster tables are flat and the skill stat map has no stats except the base
/// damage of `PoE` 1 skills.
const fn constants_json(game: Game) -> &'static str {
    match game {
        Game::Poe1 => include_str!("constants-poe1.json"),
        Game::Poe2 => include_str!("constants-poe2.json"),
    }
}

/// Returns the config options of `game` that tests use, from the exported game data without labels,
/// tooltips, and visibility rules. Each line of the fixture is an option without the fields that
/// have the usual value.
fn config_options(game: &str) -> Value {
    let lines = match game {
        "poe1" => include_str!("config-options-poe1.jsonl"),
        "poe2" => include_str!("config-options-poe2.jsonl"),
        _ => "",
    };
    let options: Vec<Value> = lines
        .lines()
        .map(|line| complete_config_option(serde_json::from_str(line).unwrap_or_default()))
        .collect();
    json!([{"name": "Options", "headings": [], "options": options}])
}

/// Returns the weapon types of `game` (`poe1` or `poe2`) as the exported game data has them.
#[must_use]
pub fn weapon_types(game: &str) -> Value {
    let text = match game {
        "poe1" => include_str!("weapon-types-poe1.json"),
        "poe2" => include_str!("weapon-types-poe2.json"),
        _ => "{}",
    };
    serde_json::from_str(text).unwrap_or_default()
}

/// Returns the boss skills of `PoE` 1 from the exported game data. Each line of the fixture is one
/// skill.
fn boss_skills() -> Value {
    let skills = include_str!("boss-skills.jsonl").lines();
    let skills = skills.filter_map(|line| serde_json::from_str::<(String, Value)>(line).ok());
    Value::Object(skills.collect())
}

/// Returns `fields` with the other fields that `usual` has.
fn with_usual(mut usual: Value, fields: Value) -> Value {
    merge(&mut usual, fields);
    usual
}

fn complete_config_option(option: Value) -> Value {
    let name = &option["name"];
    let mut option = with_usual(
        json!({"id": name, "label": name, "kind": "check", "choices": [], "default": null,
            "placeholder": null, "tooltip": null, "visibility": [], "implies": [],
            "hide_if_invalid": false, "show_all": "everywhere", "zero_applies": false,
            "has_apply": true, "effects": []}),
        option,
    );
    complete_effects(&mut option["effects"]);
    for choice in option["choices"].as_array_mut().into_iter().flatten() {
        *choice = with_usual(
            json!({"label": "", "tooltip": null, "effects": []}),
            choice.take(),
        );
        complete_effects(&mut choice["effects"]);
    }
    option
}

fn complete_effects(effects: &mut Value) {
    for effect in effects.as_array_mut().into_iter().flatten() {
        *effect = with_usual(
            json!({"enemy": false, "replaces": false, "source": "Config", "amount": null,
                "requires": null, "modifier": {"mod_type": "FLAG", "value": null, "flags": 0,
                    "keyword_flags": 0, "tags": []}}),
            effect.take(),
        );
        if let Value::Object(_) = &effect["amount"] {
            let amount = effect["amount"].take();
            effect["amount"] = with_usual(json!({"scale": 0, "offset": 0}), amount);
        }
    }
}

/// Returns the skill stat map of the base damage stats of `PoE` 1 skills.
fn base_damage_stat_map() -> Value {
    let mut map = serde_json::Map::new();
    let mut add = |stat: String, key: String, div: Value| {
        let entry = json!({"name": "SkillData", "mod_type": "LIST", "value": {"key": key},
            "flags": 0, "keyword_flags": 0, "tags": []});
        map.insert(
            stat,
            json!({"mods": [entry], "groups": [], "div": div, "mult": null, "value": null,
                "base": null, "skill_flag": null}),
        );
    };
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        let name = kind.to_lowercase();
        for (bound, suffix) in [("minimum", "Min"), ("maximum", "Max")] {
            let stat = format!("spell_{bound}_base_{name}_damage");
            add(stat, format!("{kind}{suffix}"), Value::Null);
        }
        let stat = format!("base_{name}_damage_to_deal_per_minute");
        add(stat, format!("{kind}Dot"), json!(60));
    }
    Value::Object(map)
}

/// Adds the fields of `overrides` to `base`, and replaces the values that `base` has.
fn merge(base: &mut Value, overrides: Value) {
    match (base, overrides) {
        (Value::Object(base), Value::Object(overrides)) => {
            for (key, value) in overrides {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, overrides) => *base = overrides,
    }
}

/// The JSON of all constants of `game`, with the base damage stat map in `PoE` 1.
fn constants_value(game: Game) -> Result<Value, serde_json::Error> {
    let mut constants: Value = serde_json::from_str(constants_json(game))?;
    if game == Game::Poe1 {
        constants["skill_stat_map"] = base_damage_stat_map();
    }
    Ok(constants)
}

fn load_constants<T: DeserializeOwned>(
    game: Game,
    overrides: Value,
) -> Result<T, serde_json::Error> {
    let mut constants = constants_value(game)?;
    merge(&mut constants, overrides);
    serde_json::from_value(constants)
}

/// Returns a complete set of constants of `game`.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn constants(game: Game) -> Result<GameConstants, serde_json::Error> {
    constants_with(game, json!({}))
}

/// Returns a complete set of constants of `game` with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn constants_with(game: Game, overrides: Value) -> Result<GameConstants, serde_json::Error> {
    Ok(match game {
        Game::Poe1 => GameConstants::Poe1(Box::new(poe1_constants_with(overrides)?)),
        Game::Poe2 => GameConstants::Poe2(Box::new(poe2_constants_with(overrides)?)),
    })
}

/// Returns a complete set of `PoE` 1 constants.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn poe1_constants() -> Result<Poe1Constants, serde_json::Error> {
    poe1_constants_with(json!({}))
}

/// Returns a complete set of `PoE` 1 constants with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn poe1_constants_with(overrides: Value) -> Result<Poe1Constants, serde_json::Error> {
    load_constants(Game::Poe1, overrides)
}

/// Returns a complete set of `PoE` 2 constants.
///
/// # Errors
///
/// Returns an error when the fixture lacks a constant.
pub fn poe2_constants() -> Result<Poe2Constants, serde_json::Error> {
    poe2_constants_with(json!({}))
}

/// Returns a complete set of `PoE` 2 constants with the values of the JSON object `overrides`.
///
/// # Errors
///
/// Returns an error when a value of `overrides` has the wrong type.
pub fn poe2_constants_with(overrides: Value) -> Result<Poe2Constants, serde_json::Error> {
    load_constants(Game::Poe2, overrides)
}

fn display_json(game: Game) -> Result<Value, serde_json::Error> {
    let mut display: Value = serde_json::from_str(include_str!("display.json"))?;
    merge(&mut display, json!({ "game": game }));
    Ok(display)
}

/// Returns display lists of `game` with some rows of upstream.
///
/// # Errors
///
/// Returns an error when the fixture is invalid.
pub fn display(game: Game) -> Result<DisplayData, serde_json::Error> {
    serde_json::from_value(display_json(game)?)
}

/// Returns the `PoE` 2 default weapon attack table resolved from `Data/CharacterMeleeSkills.lua`.
fn poe2_character_melee_skills() -> Value {
    json!({
        "Any": {
            "Buckler": ["ParryPlayer"],
            "CrestShield": ["ShieldBlockPlayer"],
            "Targe": ["ParryPlayer"],
            "TowerShield": ["ShieldBlockPlayer"],
        },
        "Bow": { "Any": ["MeleeBowPlayer"] },
        "Crossbow": { "Any": ["MeleeCrossbowPlayer"] },
        "Dagger": {
            "Any": ["MeleeDaggerPlayer"],
            "Dagger": ["MeleeDaggerDaggerPlayer"],
        },
        "One Hand Mace": {
            "Any": ["Melee1HMacePlayer"],
            "One Hand Mace": ["MeleeMaceMacePlayer"],
            "Two Hand Mace": ["MeleeMaceMacePlayer"],
        },
        "One Hand Sword": {
            "Any": ["MeleeSwordShieldPlayer"],
            "One Hand Sword": ["MeleeSwordSwordPlayer", "ParrySwordPlayer"],
            "Two Hand Sword": ["MeleeSwordSwordPlayer"],
            "Unarmed": ["Melee1HSwordPlayer"],
        },
        "Spear": {
            "Any": ["MeleeSpearOffHandPlayer", "SpearThrowPlayer"],
            "Unarmed": ["MeleeSpearPlayer", "SpearThrowPlayer"],
        },
        "TrapTool": { "Any": ["ShrapnelTrapThrowPlayer"] },
        "Two Hand Mace": {
            "Any": ["Melee2HMacePlayer"],
            "One Hand Mace": ["MeleeMaceMacePlayer"],
            "Two Hand Mace": ["MeleeMaceMacePlayer"],
        },
        "Two Hand Sword": {
            "Any": ["Melee2HSwordPlayer"],
            "One Hand Sword": ["MeleeSwordSwordPlayer", "ParrySwordPlayer"],
            "Two Hand Sword": ["MeleeSwordSwordPlayer"],
        },
        "Unarmed": {
            "Dagger": ["MeleeDaggerPlayer"],
            "One Hand Mace": ["Melee1HMacePlayer"],
            "One Hand Sword": ["Melee1HSwordPlayer"],
            "Two Hand Mace": ["Melee1HMacePlayer"],
            "Two Hand Sword": ["Melee1HSwordPlayer"],
        },
        "Warstaff": { "Any": ["MeleeQuarterstaffPlayer"] },
    })
}

/// The exported jewel radii: `PoE` 1 `data.jewelRadii["3_16"]` and `PoE` 2
/// `data.jewelRadii["0_1"]`, with `PassiveTreeJewelDistanceMultiplier` (1.2 and 0.84).
#[must_use]
pub fn jewel_radii(game: Game) -> Value {
    let radius = |label: &str, size: &str, (inner, outer): (f64, f64), color: &str| {
        json!({"label": label, "size": size, "inner": inner, "outer": outer, "color": color,
            "increased": label.starts_with("Increased ")})
    };
    let disc = |size: &str, outer, color| radius(size, size, (0.0, outer), color);
    let ring = |size: &str, ring, color| radius("Variable", size, ring, color);
    let increased =
        |size: &str, outer, color| radius(&format!("Increased {size}"), size, (0.0, outer), color);
    Value::Array(match game {
        Game::Poe1 => vec![
            disc("Small", 960.0, "#bb6600"),
            disc("Medium", 1440.0, "#66ffcc"),
            disc("Large", 1800.0, "#2222cc"),
            disc("Very Large", 2400.0, "#c100ff"),
            disc("Massive", 2880.0, "#0b9300"),
            ring("Small", (960.0, 1320.0), "#d35400"),
            ring("Medium", (1320.0, 1680.0), "#66ffcc"),
            ring("Large", (1680.0, 2040.0), "#2222cc"),
            ring("Very Large", (2040.0, 2400.0), "#c100ff"),
            ring("Massive", (2400.0, 2880.0), "#0b9300"),
        ],
        Game::Poe2 => vec![
            disc("Small", 840.0, "#bb6600"),
            disc("Medium", 966.0, "#66ffcc"),
            disc("Large", 1092.0, "#2222cc"),
            disc("Very Large", 1260.0, "#c100ff"),
            ring("Very Small", (546.0, 798.0), "#d35400"),
            ring("Small", (672.0, 924.0), "#66ffcc"),
            ring("Medium-Small", (798.0, 1050.0), "#2222cc"),
            ring("Medium", (924.0, 1176.0), "#c100ff"),
            ring("Medium-Large", (1050.0, 1302.0), "#0b9300"),
            ring("Large", (1176.0, 1428.0), "#ffcc00"),
            ring("Very Large", (1386.0, 1638.0), "#ff6600"),
            ring("Massive", (1512.0, 1764.0), "#0099ff"),
            increased("Small", 1176.0, "#bb6600"),
            increased("Medium", 1352.4, "#66ffcc"),
            increased("Large", 1528.8, "#2222cc"),
            increased("Very Large", 1764.0, "#c100ff"),
        ],
    })
}

/// The `attribute_options` of a `PoE` 2 tree bundle: the three attributes, and the
/// Traveller's Wisdom options that need node 46454, as in the `0_5` tree.
#[must_use]
pub fn poe2_attribute_options() -> Value {
    let option = |name: &str, stat: &str, unlocked_by: &[u32]| {
        let icon = format!(
            "Art/2DArt/SkillIcons/passives/plus{}.dds",
            name.to_lowercase()
        );
        json!({"name": name, "stats": [stat], "unlocked_by": unlocked_by, "icon": icon})
    };
    json!([
        option("Strength", "+5 to Strength", &[]),
        option("Dexterity", "+5 to Dexterity", &[]),
        option("Intelligence", "+5 to Intelligence", &[]),
        option("Damage", "5% increased Damage", &[46454]),
        option(
            "Defences",
            "5% increased Armour, Evasion and Energy Shield",
            &[46454]
        ),
        option("Cost Efficiency", "5% increased Cost Efficiency", &[46454]),
    ])
}

/// The `PoE` 1 pantheon gods with the ids that builds save. Each has one soul without lines.
fn poe1_pantheons() -> Value {
    let majors = ["TheBrineKing", "Lunaris", "Solaris", "Arakaali"];
    let minors = [
        "Gruthkul", "Yugul", "Abberath", "Tukohama", "Garukhan", "Ralakesh", "Ryslatha", "Shakari",
    ];
    let god = |id: &str, major: bool| {
        json!({"id": id, "major": major,
            "souls": [{"name": format!("Soul of {id}"), "lines": []}]})
    };
    let gods = majors.iter().map(|id| god(id, true));
    Value::Array(gods.chain(minors.iter().map(|id| god(id, false))).collect())
}

/// Adds a table to the game data JSON `tables` for each table that it lacks: the Legion table with
/// one passive, the `PoE` 1 tattoos with one entry, the config options that tests use, the weapon
/// types, the jewel radii, the committed `PoE` 1 cluster jewels, and the other tables empty. Also
/// completes the gems, the skills, the minions, and the rune slots.
#[must_use]
pub fn complete_game_data(tables: Value) -> Value {
    let game = tables["game"].as_str().unwrap_or_default();
    let mut data = json!({
        "bases": [], "gems": [], "skills": [], "minions": {}, "uniques": [], "rares": [], "item_affixes": [],
        "config_options": config_options(game),
        "boss_skills": boss_skills(),
        "flavour_text": [],
        "stat_descriptions": {"scopes": {}, "value_names": {}},
        "costs": costs(),
        "mod_scalability": {},
        "weapon_types": weapon_types(game),
        "jewel_radii": jewel_radii(if game == "poe2" { Game::Poe2 } else { Game::Poe1 }),
        "legion": {
            "nodes": [{"id": "vaal_keystone_1", "name": "Divine Flesh",
                "stat_lines": ["All Damage taken bypasses Energy Shield",
                    "50% of Elemental Damage taken as Chaos Damage",
                    "+5% to maximum Chaos Resistance"],
                "sorted_stats": ["keystone_divine_flesh"],
                "stats": [{"key": "keystone_divine_flesh", "index": 1, "min": 1, "max": 1,
                    "fmt": "d"}]}],
            "additions": [], "abyss_notable_names": {},
        },
    });
    if tables["game"] == "poe1" {
        let (cluster_jewels, cluster_special_skills) = poe1_cluster_tables();
        data["cluster_jewels"] = cluster_jewels;
        data["cluster_special_skills"] = cluster_special_skills;
        data["crucible"] = json!({"mods": [], "caster_uniques": [], "minion_uniques": []});
        data["enchantments"] = json!({
            "sources": [{"id": "ENDGAME", "label": "Eternal Labyrinth"}],
            "helmet": {},
            "by_type": {}
        });
        data["vestigial_mods"] = json!([{
            "id": "DivergentTest",
            "unique_title": "Test Unique",
            "group": "TestGroup",
            "lines": ["+10 to Intelligence"],
            "mod_tags": []
        }]);
        data["unique_valid_bases"] = json!({});
        data["tattoos"] = json!([{"name": "Acrobatics", "icon": "icon.png",
            "active_effect_image": "effect.png", "stats": ["Acrobatics"],
            "target_type": "Keystone", "target_value": "", "min_connected": 0, "legacy": false,
            "override_type": "KeystoneTattoo"}]);
        data["pantheons"] = poe1_pantheons();
    }
    if tables["game"] == "poe2" {
        data["character_melee_skills"] = poe2_character_melee_skills();
        data["character_skill_display_mods"] = json!({
            "Shield": {
                "grants skill: parry": {"skill_id": "ParryPlayer", "off_hand_only": false},
                "grants skill: raise shield": {"skill_id": "ShieldBlockPlayer", "off_hand_only": false}
            }
        });
    }
    if let (Value::Object(data), Value::Object(tables)) = (&mut data, tables) {
        data.extend(tables);
    }
    for gem in data["gems"].as_array_mut().into_iter().flatten() {
        let game_id = gem["id"].clone();
        add_defaults(
            gem,
            json!({"granted_effect_display_order": [], "listing": "listed", "game_id": game_id,
                "is_lineage": false, "tag_string": "", "gem_type": null, "tier": null,
                "weapon_requirements": null, "secondary_effect_name": null}),
        );
    }
    let runes = data.get_mut("runes").and_then(Value::as_array_mut);
    for rune in runes.into_iter().flatten() {
        for slot in rune["slots"].as_array_mut().into_iter().flatten() {
            add_defaults(slot, json!({"limit": null, "limit_id": null}));
        }
    }
    for skill in data["skills"].as_array_mut().into_iter().flatten() {
        *skill = complete_skill(skill.take());
    }
    let is_poe2 = data["game"] == "poe2";
    for (_, minion) in data["minions"].as_object_mut().into_iter().flatten() {
        complete_minion(minion, is_poe2);
    }
    data
}

/// The resources of skill costs of upstream `PoE` 2 `Data/Costs.lua`. They are a superset of those
/// of `PoE` 1.
fn costs() -> Value {
    let costs = [
        ("Mana", "{0} Mana", 1),
        ("Life", "{0} Life", 1),
        ("ES", "{0} Energy Shield", 1),
        ("Rage", "{0} Rage", 1),
        ("Ward", "{0} Runic Ward", 1),
        ("ManaPercent", "{0}% Mana", 1),
        ("LifePercent", "{0}% Life", 1),
        ("WardPercent", "{0}% Runic Ward", 1),
        ("UnreservedManaPercent", "{0}% Unreserved Mana ", 1),
        ("ManaPerMinute", "{0} Mana per second", 60),
        ("LifePerMinute", "{0} Life per second", 60),
        ("ManaPercentPerMinute", "{0}% Mana per second", 60),
        ("LifePercentPerMinute", "{0}% Life per second", 60),
        ("ESPerMinute", "{0} Energy Shield per second", 60),
        ("ESPercentPerMinute", "{0}% Energy Shield per second", 60),
        ("ESPercent", "{0}% Energy Shield", 1),
        ("RagePerMinute", "{0} Rage per second", 60),
        ("WardPerMinute", "{0} Runic Ward per second", 60),
        ("Soul", "{0} Souls Per Use", 1),
    ];
    costs
        .iter()
        .map(|(resource, text, divisor)| json!({"resource": resource, "text": text, "divisor": divisor}))
        .collect()
}

/// Adds the fields of `defaults` that `object` lacks.
fn add_defaults(object: &mut Value, defaults: Value) {
    let given = std::mem::replace(object, defaults);
    merge(object, given);
}

/// Adds the tags of a monster to the minion JSON `minion`, and in `PoE` 2 the stats of a specter
/// and of a companion.
fn complete_minion(minion: &mut Value, is_poe2: bool) {
    add_defaults(minion, json!({"monster_tags": []}));
    if !is_poe2 {
        return;
    }
    let defaults = json!({"spectre_reservation": 0, "companion": {"fire_resist": 0,
        "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "reservation": 0}});
    add_defaults(minion, defaults);
}

/// Adds the fields that the skill JSON `skill` lacks, with the values of a skill that does not use
/// them.
#[must_use]
pub fn complete_skill(mut skill: Value) -> Value {
    let levels = skill.get_mut("levels").and_then(Value::as_array_mut);
    for level in levels.into_iter().flatten() {
        let defaults = json!({"vaal_stored_uses": null, "soul_prevention_duration": null,
            "pvp_damage_multiplier": null});
        add_defaults(level, defaults);
    }
    let defaults = json!({"add_flags": [], "weapon_types": [], "minion_skill_types": [],
        "ignore_minion_types": false, "cannot_be_supported": false, "parts": [], "side_bar": "show",
        "gem_families": [], "minion_uses": [], "minion_item_source": "player",
        "add_minion_list": [], "supported_actor": "any", "supported_skills": "any",
        "origin": "gem", "color": null, "quality_stats": [], "alt_quality_stats": [],
        "cast_time": null, "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": [], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [], "description": null,
        "flavour_text": [], "legacy": false, "hidden": false});
    add_defaults(&mut skill, defaults);
    skill
}

/// A level 1 spell skill (or a support skill for spells when `is_support`) whose one stat set
/// has `stat_keys` with `values` and the stat mods of `stat_map`.
#[must_use]
pub fn level_one_spell_skill(
    id: &str,
    is_support: bool,
    stat_keys: &Value,
    values: &Value,
    stat_map: &Value,
) -> Value {
    let level = json!({"stat_interpolation": [], "cost": {}, "reservation": {}, "level": 1, "level_requirement": 1,
                       "cooldown": null, "stored_uses": null, "crit_chance": 0.0,
                       "base_multiplier": null, "attack_speed_multiplier": null,
                       "damage_effectiveness": 1.0});
    let stat_set = json!({"base_flags": [], "stat_keys": stat_keys, "stat_map": stat_map, "constant_stats": [],
                          "levels": [{"stat_interpolation": [], "level": 1, "values": values}], "label": null,
                          "base_effectiveness": null, "incremental_effectiveness": null});
    complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": is_support, "cast_time": 1.0,
        "skill_types": if is_support { json!([]) } else { json!(["Spell", "Damage", "Hit"]) },
        "require_skill_types": if is_support { json!(["Spell"]) } else { json!([]) },
        "base_mods": [], "exclude_skill_types": [], "add_skill_types": [],
        "levels": [level], "stat_sets": [stat_set],
    }))
}

/// Writes the data files of `game` that a data directory needs besides its trees and game data.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_data_files(game: Game, data_dir: &Path) -> io::Result<()> {
    fs::write(
        data_dir.join(format!("constants-{game}.json")),
        constants_value(game)?.to_string(),
    )?;
    fs::write(
        data_dir.join(format!("display-{game}.json")),
        display_json(game)?.to_string(),
    )?;
    fs::write(
        data_dir.join(format!("keywords-{game}.json")),
        keywords::keywords_json(game)?.to_string(),
    )?;
    if game == Game::Poe1 {
        write_timeless_tables(data_dir)?;
    }
    Ok(())
}

/// Writes an empty timeless jewel lookup table for every jewel type, so that a `PoE` 1 bundle in
/// `data_dir` loads.
///
/// # Errors
///
/// Returns an error when a file cannot be written.
pub fn write_timeless_tables(data_dir: &Path) -> io::Result<()> {
    let dir = data_dir.join("timeless");
    fs::create_dir_all(&dir)?;
    for file in TimelessLuts::table_files() {
        write_timeless_table(&dir.join(file), &[])?;
    }
    Ok(())
}

/// Writes the timeless jewel lookup table file `path` with the inflated contents `table`.
///
/// # Errors
///
/// Returns an error when the file cannot be written.
pub fn write_timeless_table(path: &Path, table: &[u8]) -> io::Result<()> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(table)?;
    fs::write(path, encoder.finish()?)
}
