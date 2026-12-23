//! Integration tests for the `PoE` 1 calculation pipeline on small deterministic builds.

mod calc {
    mod ailments;
    mod breakdown;
    mod charges;
    mod clusters;
    mod dot;
    mod fixtures;
    mod items {
        mod card;
        mod catalysts;
        mod equipment;
        mod flavour;
        mod reminders;
        mod rings;
    }
    mod masteries_statmap;
    mod setup;
    mod skill_fixtures;
    mod buffs {
        mod aura_counts;
        mod auras;
        mod curses;
        mod debuffs;
        mod effect_lists;
        mod flasks;
        mod minions {
            mod animate_guardian;
            mod limits;
        }
        mod named_buffs;
        mod party {
            mod export;
            mod members;
        }
        mod reservation;
        mod self_buffs;
        mod self_debuffs;
        mod shrines;
        mod states;
        pub(super) mod tinctures;
    }
    mod defense {
        mod ally_pools;
        mod attributes;
        mod block;
        mod boss_skills;
        mod damage_taken;
        mod defenses;
        mod ehp_search;
        mod enemy_defaults;
        mod life_pools;
        mod map_affixes;
        mod maxhit_ehp;
        mod pantheon;
        mod regeneration;
        mod stacks;
    }
    mod jewels {
        mod node_tooltip;
        mod radius_effects;
        mod radius_jewels;
        mod timeless_abyss_jewels;
        mod timeless_jewels;
        mod timeless_seed_scan;
        mod tree_annotations;
    }
    mod offense {
        mod calcs_tab;
        mod config;
        mod costs {
            mod leech;
            mod life;
            mod warnings;
        }
        mod cull;
        mod damage;
        mod mines;
        mod minions;
        mod mirage;
        mod pipeline;
        mod projectiles;
        mod recent_conditions;
        mod skill_stats;
        mod totems;
        mod warcries;
        mod weapons {
            pub(super) mod disabled;
            mod hand_tables;
            mod item_lines;
            mod types;
            mod unarmed;
            mod wielded;
        }
    }
    mod skills {
        mod cooldown;
        mod disable_reasons;
        mod disabled;
        mod gem_levels;
        mod granted_skills;
        mod main_skill;
        mod pacts;
        mod rules;
        mod skill_parts;
        mod skill_types;
        mod sockets;
        mod soul_eater;
        mod supports {
            mod compatibility;
            mod group_effects;
            mod imbued;
            mod slot;
            mod stats;
        }
        mod triggers {
            mod messages;
            mod rates;
            pub(super) mod sources;
        }
        mod weapon_swap;
    }
}

use std::fmt::Write;
#[path = "common/parser.rs"]
mod common_parser;

use pob_core::CalcRequest;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::ModType;
use pob_data_gen::constants::{HighPrecisionMod, Poe1Constants};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::{
    CalcResponse, Poe1CalcOutput, Poe1GameData, calculate_build, calculate_request,
};
use pob_poe1::mod_parser::ModParser;
use serde_json::{Value, json};

/// Returns a `PoE` 1 modifier parser built once from the committed workspace game data.
fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A passive node definition for [`tree`].
struct Node(u32, &'static str, &'static str, &'static [&'static str]);

/// Starting node of the Marauder (class 1) in the test tree.
const START: u32 = 1;

fn node_json(node: &Node) -> Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": node.0, "name": node.1, "kind": node.2, "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": node.3, "grant_passive_points": 0
    })
}

/// Builds a tree with a Marauder and a Witch class and the given nodes.
fn tree(nodes: &[Node]) -> Result<PassiveTreeData, serde_json::Error> {
    let class = |id: u32, name: &str, s: u32, d: u32, i: u32| {
        json!({"id": id, "name": name, "base_str": s, "base_dex": d, "base_int": i,
               "start_node": START, "ascendancies": []})
    };
    let value = json!({
        "mastery_effects": {},
        "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
        "classes": [class(1, "Marauder", 32, 14, 14), class(3, "Witch", 14, 14, 32)],
        "groups": [],
        "nodes": nodes.iter().map(node_json).collect::<Vec<_>>(),
    });
    serde_json::from_value(value)
}

fn base_json(name: &str, item_type: &str, armor: &Value, weapon: &Value) -> Value {
    json!({
        "implicit_mod_types": [],
        "name": name, "base_id": null, "item_type": item_type, "sub_type": null,
        "socket_limit": null, "tags": [], "implicit": null, "req_level": 1, "req_str": 0,
        "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false, "weapon": weapon, "armour": armor,
        "flask": null, "charm": null, "tincture": null
    })
}

fn aura_gem(name: &str, is_support: bool) -> Value {
    let tags = if is_support {
        json!(["support"])
    } else {
        json!(["aura", "grants_active_skill", "spell"])
    };
    json!({"additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed", "id": format!("Gem{name}"), "name": name, "granted_effect_id": name,
           "game_id": format!("Gem{name}"),
           "secondary_granted_effect_id": null, "tags": tags, "req_str": 0, "req_dex": 0,
           "req_int": 0, "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": is_support})
}

/// Skill flags that upstream skills with these skill types have.
fn skill_flags(types: &[&str]) -> Vec<&'static str> {
    [
        ("Attack", "attack"),
        ("Spell", "spell"),
        ("Melee", "melee"),
        ("Projectile", "projectile"),
        ("Area", "area"),
        ("Chains", "chaining"),
        ("SummonsTotem", "totem"),
        ("Trapped", "trap"),
        ("RemoteMined", "mine"),
    ]
    .into_iter()
    .filter_map(|(name, flag)| types.contains(&name).then_some(flag))
    .collect()
}

fn skill_levels(extra: &Value) -> Value {
    let level = |n: u32| {
        let mut value = json!({
            "stat_interpolation": [],
            "level": n, "level_requirement": 1, "crit_chance": null,
            "damage_effectiveness": null, "base_multiplier": null,
            "attack_speed_multiplier": null, "cooldown": null, "stored_uses": null,
            "cost": {}, "reservation": {}
        });
        for (key, entry) in extra.as_object().into_iter().flatten() {
            value[key] = entry.clone();
        }
        value
    };
    json!([level(1), level(2)])
}

fn stat_set(stat: &str, values: [f64; 2]) -> Value {
    let level = |n: u32, value: f64| json!({"level": n, "actor_level": null, "stat_interpolation": [1], "values": [value]});
    json!([{"base_flags": [], "stat_map": {}, "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [stat], "constant_stats": [],
            "levels": [level(1, values[0]), level(2, values[1])]}])
}

/// Determination: an aura of 100 (level 1) or 120 (level 2) armor. It reserves 50 percent of mana.
fn aura_skill() -> Value {
    let stat = "base_physical_damage_reduction_rating";
    let mut stat_sets = stat_set(stat, [100.0, 120.0]);
    let mut mapping = stat_map("Armour", "BASE", &Value::Null);
    mapping["mods"][0]["tags"] = json!([{"type": "GlobalEffect", "effectType": "Aura"}]);
    stat_sets[0]["stat_map"] = json!({ stat: mapping });
    pob_fixtures::complete_skill(
        json!({"quality_stats": [], "alt_quality_stats": [], "id": "Determination", "name": "Determination", "is_support": false,
           "cast_time": 0, "base_effectiveness": null, "incremental_effectiveness": null,
           "damage_effectiveness": null, "skill_types": ["Aura", "HasReservation", "Spell"],
           "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
           "levels": skill_levels(&json!({"reservation": {"manaReservationPercent": 50}})),
           "stat_sets": stat_sets}),
    )
}

/// `TestAuraSupport`: 50 percent increased aura effect and a 30 percent more mana multiplier.
fn support_skill() -> Value {
    pob_fixtures::complete_skill(
        json!({"quality_stats": [], "alt_quality_stats": [], "id": "TestAuraSupport", "name": "TestAuraSupport", "is_support": true, "cast_time": null,
           "base_effectiveness": null, "incremental_effectiveness": null,
           "damage_effectiveness": null, "skill_types": [], "require_skill_types": ["Aura"],
           "add_skill_types": [], "exclude_skill_types": [],
           "levels": skill_levels(&json!({"mana_multiplier": 30.0})),
           "stat_sets": stat_set("aura_effect_+%", [50.0, 50.0])}),
    )
}

/// Awakened version of `TestAuraSupport`: 80 percent increased aura effect.
fn awakened_support_skill() -> Value {
    let mut skill = support_skill();
    skill["id"] = json!("AwakenedTestAuraSupport");
    skill["name"] = json!("AwakenedTestAuraSupport");
    skill["plus_version_of"] = json!("TestAuraSupport");
    skill["stat_sets"] = stat_set("aura_effect_+%", [80.0, 80.0]);
    skill
}

fn stat_map(name: &str, mod_type: &str, value: &Value) -> Value {
    let entry = json!({
        "tags": [],
        "flags": 0,
        "keyword_flags": 0,
        "name": name,
        "mod_type": mod_type,
        "value": value,
    });
    json!({"skill_flag": null, "base": null, "value": null, "mult": null, "div": null, "groups": [], "mods": [entry]})
}

/// Game constants with the stat map of the test skills and flat monster tables.
fn constants() -> Result<Poe1Constants, serde_json::Error> {
    let mut constants = pob_fixtures::poe1_constants_with(json!({
        "monster_tables": {"monsterDamageTable": [100.0], "monsterAccuracyTable": [10.0]},
        "skill_stat_map": {
            "support_more_damage": stat_map("Damage", "MORE", &json!(null)),
            "attack_minimum_added_fire_damage": stat_map("FireMin", "BASE", &json!(null)),
            "attack_maximum_added_fire_damage": stat_map("FireMax", "BASE", &json!(null)),
            "aura_effect_+%": {
            "mods": [{"name": "AuraEffect", "mod_type": "INC", "value": null, "flags": 0,
                      "keyword_flags": 0, "tags": []}],
            "groups": [], "div": null, "mult": null, "value": null, "base": null,
            "skill_flag": null}},
    }))?;
    for (name, mod_type) in [("CritChance", ModType::More), ("ColdResist", ModType::Base)] {
        constants.high_precision_mods.push(HighPrecisionMod {
            name: name.to_owned(),
            mod_type,
            precision: 2,
        });
    }
    Ok(constants)
}

/// A support gem for attack skills with one stat.
fn attack_support(name: &str, stat: &str, values: &[f64; 2]) -> Value {
    let mut stats = stat_set(stat, *values);
    if stat.contains("minimum") {
        let other = stat.replace("minimum", "maximum");
        stats[0]["stat_keys"] = json!([stat, other]);
        for level in stats[0]["levels"].as_array_mut().into_iter().flatten() {
            level["stat_interpolation"] = json!([1, 1]);
            level["values"] = json!([values[0], values[0] * 2.0]);
        }
    }
    pob_fixtures::complete_skill(
        json!({"quality_stats": [], "alt_quality_stats": [], "id": name, "name": name, "is_support": true, "cast_time": null,
           "base_effectiveness": null, "incremental_effectiveness": null,
           "damage_effectiveness": null, "skill_types": [], "require_skill_types": ["Attack"],
           "add_skill_types": [], "exclude_skill_types": [],
           "levels": skill_levels(&json!({})), "stat_sets": stats}),
    )
}

/// Game data with a Plate Vest, a Buckler, a Rusted Sword, a fishing rod, and the `TestStrike`
/// gem.
fn data() -> Result<GameDataBundle, serde_json::Error> {
    let armor = |a: f64, e: f64, es: f64, block: f64| {
        json!({"armour_min": a, "armour_max": a, "evasion_min": e, "evasion_max": e,
               "energy_shield_min": es, "energy_shield_max": es, "ward_min": 0, "ward_max": 0,
               "block_chance": block, "movement_penalty": 0})
    };
    let sword = json!({
        "phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0,
        "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
        "crit_chance_base": 5.0, "attack_rate_base": 1.5, "range": 11, "reload_time_base": null
    });
    let level = json!({
        "stat_interpolation": [],
        "level": 1, "level_requirement": 1, "crit_chance": null, "damage_effectiveness": null,
        "base_multiplier": 1.0, "attack_speed_multiplier": null, "cooldown": null,
        "stored_uses": null, "cost": {}, "reservation": {}
    });
    let mut flask = base_json("Granite Flask", "Flask", &Value::Null, &Value::Null);
    flask["base_id"] = json!("Metadata/Items/Flasks/FlaskUtility5");
    flask["flask"] = json!({"life": 0, "mana": 0, "duration": 6, "charges_used": 30,
                            "charges_max": 60, "buff": ["+1500 to Armour"]});
    let value = pob_fixtures::complete_game_data(json!({
        "game": "poe1", "upstream_commit": "test",
        "bases": [
            flask,
            base_json("Plate Vest", "Body Armour", &armor(100.0, 0.0, 0.0, 0.0), &Value::Null),
            base_json("Heavy Plate", "Body Armour", &json!({"armour_min": 100, "armour_max": 100,
                "evasion_min": 0, "evasion_max": 0, "energy_shield_min": 0, "energy_shield_max": 0,
                "ward_min": 0, "ward_max": 0, "block_chance": 0, "movement_penalty": 5}), &Value::Null),
            base_json("Shagreen Vest", "Body Armour", &armor(0.0, 100.0, 0.0, 0.0), &Value::Null),
            base_json("Buckler", "Shield", &armor(0.0, 50.0, 0.0, 20.0), &Value::Null),
            base_json("Rusted Sword", "One Handed Sword", &Value::Null, &sword),
            base_json("Test Wand", "Wand", &Value::Null, &sword),
            base_json("Test Rod", "Fishing Rod", &Value::Null, &sword),
        ],
        "gems": [
            aura_gem("Determination", false),
            aura_gem("TestAuraSupport", true),
            aura_gem("AwakenedTestAuraSupport", true),
            aura_gem("Brutality", true),
            aura_gem("Added Fire", true),
            {"additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed", "id": "Metadata/Items/Gems/SkillGemTestStrike", "name": "TestStrike",
                  "granted_effect_id": "TestStrike", "secondary_granted_effect_id": null,
                  "tags": ["attack", "grants_active_skill", "melee"], "req_str": 0, "req_dex": 0, "req_int": 0,
                  "natural_max_level": 20, "tag_string": "", "is_lineage": false, "is_support": false}],
        "skills": [aura_skill(), support_skill(), awakened_support_skill(),
            attack_support("Brutality", "support_more_damage", &[30.0, 30.0]),
            attack_support("Added Fire", "attack_minimum_added_fire_damage", &[10.0, 10.0]), {"quality_stats": [], "alt_quality_stats": [], "id": "TestStrike", "name": "TestStrike", "is_support": false, "cast_time": 1,
                    "base_effectiveness": null, "incremental_effectiveness": null,
                    "damage_effectiveness": null, "skill_types": ["Attack", "Melee"],
                    "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
                    "levels": [level],
                    "stat_sets": [{"base_flags": ["attack", "melee"], "stat_map": {}, "label": null, "base_effectiveness": null,
                                   "incremental_effectiveness": null, "stat_keys": [],
                                   "constant_stats": [], "levels": []}]}],
    }));
    serde_json::from_value(value)
}

/// One equipped item for [`build_xml`].
struct Gear {
    slot: &'static str,
    text: String,
}

/// Builds a rare item text. `lines` are the property and mod lines after the base name.
fn item(base: &str, lines: &[&str]) -> String {
    let mut text = format!("Rarity: RARE\nTest Item\n{base}\nItem Level: 80\nImplicits: 0\n");
    text.push_str(&lines.join("\n"));
    text
}

/// Build options for [`build_xml`].
struct Spec<'a> {
    class: &'a str,
    level: u32,
    nodes: &'a [u32],
    gear: &'a [Gear],
    config: &'a [&'a str],
    skill: bool,
    /// Extra gems in the main skill group.
    gems: &'a str,
    /// Extra `<Skill>` groups.
    groups: &'a str,
    /// Extra elements inside `<Spec>`.
    tree_xml: &'a str,
    /// The active item set uses the second weapon set.
    second_weapon_set: bool,
    /// The `<Party>` element.
    party: &'a str,
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Self {
            class: "Marauder",
            level: 1,
            nodes: &[],
            gear: &[],
            config: &[],
            skill: false,
            gems: "",
            groups: "",
            tree_xml: "",
            second_weapon_set: false,
            party: "",
        }
    }
}

fn build_xml(spec: &Spec<'_>) -> Result<BuildDocument, Box<dyn std::error::Error>> {
    let nodes = spec
        .nodes
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut items = String::new();
    let mut slots = String::new();
    for (i, gear) in spec.gear.iter().enumerate() {
        let id = i + 1;
        write!(items, "<Item id=\"{id}\">{}</Item>", gear.text)?;
        let active = if gear.slot.starts_with("Flask") {
            " active=\"true\""
        } else {
            ""
        };
        write!(
            slots,
            "<Slot name=\"{}\" itemId=\"{id}\"{active}/>",
            gear.slot
        )?;
    }
    let mut inputs = spec.config.join("");
    if !inputs.contains("enemyIsBoss") {
        inputs.push_str("<Input name=\"enemyIsBoss\" string=\"None\"/>");
    }
    let cleave = if spec.skill {
        "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"Weapon 1\"><Gem nameSpec=\"TestStrike\" \
         level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>{GEMS}</Skill>"
            .replace("{GEMS}", spec.gems)
    } else {
        String::new()
    };
    let skills = format!(
        "<Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{cleave}{}</SkillSet></Skills>",
        spec.groups
    );
    let xml = format!(
        "<PathOfBuilding><Build level=\"{}\" className=\"{}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"{}\" nodes=\"{nodes}\">{}</Spec></Tree>{skills}\
         <Items activeItemSet=\"1\">{items}<ItemSet id=\"1\" useSecondWeaponSet=\"{}\">{slots}</ItemSet></Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{inputs}</ConfigSet></Config>{}\
         </PathOfBuilding>",
        spec.level,
        spec.class,
        if spec.class == "Witch" { 3 } else { 1 },
        spec.tree_xml,
        spec.second_weapon_set,
        spec.party,
    );
    Ok(BuildDocument::parse(&xml)?)
}

/// Calculates a build against the test tree and game data.
fn run(spec: &Spec<'_>, nodes: &[Node]) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    Ok(calculate_build(
        &build_xml(spec)?,
        &tree(nodes)?,
        &data()?,
        &constants()?,
        parser(),
    )?)
}

/// Calculates a build against the default start node and a custom game data bundle.
fn run_with_bundle(
    spec: &Spec<'_>,
    bundle: &GameDataBundle,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    Ok(calculate_build(
        &build_xml(spec)?,
        &tree(&[Node(START, "Marauder", "class_start", &[])])?,
        bundle,
        &constants()?,
        parser(),
    )?)
}

/// Calculates a build against the test tree and game data with `request`.
fn run_request(
    spec: &Spec<'_>,
    nodes: &[Node],
    request: &CalcRequest<'_>,
) -> Result<CalcResponse, Box<dyn std::error::Error>> {
    let (tree, data, constants) = (tree(nodes)?, data()?, constants()?);
    let game = Poe1GameData::new(&tree, &data, &constants, parser());
    Ok(calculate_request(&build_xml(spec)?, &game, request)?)
}
