//! Deterministic synthetic `PoE` 2 builds for the calculation pipeline.

mod active_skills;
mod breakdown;
mod calcs_tab;
#[path = "../common/mod.rs"]
mod common;
#[path = "../common/parser.rs"]
mod common_parser;
mod config_and_wordings;
mod config_usage;
mod crit_breakdown;
mod damage;
mod defense;
mod equipment;
mod items;
mod offense;
mod passive_tree;
mod skills;
mod survivability;

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::{CharacterClasses, Poe2Constants};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcError, CalcOutput, CalcResult};
use pob_poe2::mod_parser::{ModParser, ParseResult};
use serde_json::json;

pub(crate) fn shipped_parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

pub(crate) fn parse_mod(line: &str) -> ParseResult {
    shipped_parser().parse_mod(line)
}

pub(crate) fn calculate_build(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Result<CalcResult, CalcError> {
    let parser = ModParser::from_tree(data, tree, constants);
    pob_poe2::calc::calculate_build(doc, tree, data, constants, &parser)
}

pub(crate) fn item_card(
    raw: &pob_core::build_xml::RawItem,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    level: u32,
) -> pob_core::item::card::ItemCard {
    let parser = ModParser::new(data, &pob_data_gen::tree::TreeNames::default(), constants);
    pob_poe2::calc::item_card(raw, data, constants, &parser, level)
}

pub(crate) fn passive_tree_annotations(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> pob_core::tree_annotations::PassiveTreeAnnotations {
    let constants = pob_fixtures::cached_poe2_constants();
    let parser = ModParser::from_tree(data, tree, constants);
    let game = pob_poe2::calc::Poe2GameData::new(tree, data, constants, &parser);
    pob_poe2::calc::passive_tree_annotations(doc, game)
}

pub(crate) fn parse_item(text: &str) -> pob_poe2::item::Item {
    pob_poe2::item::parse_item(text, shipped_parser())
}

/// Small tree: one class start, plain nodes, attribute nodes, and a Chaos Inoculation node.
fn tree() -> Result<PassiveTreeData, String> {
    let node = |id: u32, name: &str, stats: &[&str]| {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": id, "name": name, "kind": "normal", "ascendancy_name": null,
            "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
            "out_edges": [], "in_edges": [], "stats": stats, "grant_passive_points": 0
        })
    };
    let bundle = json!({
        "mastery_effects": {},
        "attribute_options": pob_fixtures::poe2_attribute_options(),
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "test",
        "classes": [{
            "id": 7, "name": "Sorceress", "base_str": 7, "base_dex": 7, "base_int": 15,
            "start_node": 1, "ascendancies": []
        }],
        "groups": [],
        "nodes": [
            node(1, "Start", &[]),
            node(2, "Life", &["+10 to maximum Life", "20% increased maximum Life"]),
            node(3, "Attribute", &["+5 to any Attribute"]),
            node(4, "Attribute", &["+5 to any Attribute"]),
            node(5, "Fire", &["+30% to Fire Resistance"]),
            node(6, "Cold", &["+40% to Cold Resistance"]),
            node(7, "Inoculation", &["Maximum Life is 1"]),
            node(8, "Spirit", &["+30 to Spirit"]),
            node(9, "Blood Magic", &["Removes all Mana"]),
            node(10, "Life To Shield", &["50% of Maximum Life Converted to Energy Shield"]),
            node(11, "Eldritch Battery", &["Convert 100% of maximum Energy Shield to maximum Mana"]),
            node(12, "Body Shield", &["50% increased Energy Shield from Equipped Body Armour"]),
            node(14, "Catlike Agility", &[
                "25% increased Evasion Rating",
                "40% increased Evasion Rating if you've Dodge Rolled Recently",
            ]),
            node(15, "Channeller", &["40% increased Evasion Rating while Channelling"]),
            node(16, "Surrounded Evasion", &["30% increased Evasion Rating while Surrounded"]),
            node(17, "Crowd Seeker", &["Require 4 fewer enemies to be Surrounded"]),
            node(18, "Grace", &["Cannot gain Spirit from Equipment"]),
            node(46454, "Traveller's Wisdom", &[]),
            switchable_node(),
            variant_node(),
            variant_requirement(31, "Banner", Some(102), "+10 to maximum Life"),
            variant_requirement(32, "Banner Preview", None, "+99 to maximum Life"),
        ]
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

/// Notable that becomes another node for a Sorceress or a Druid (`PassiveSpec.lua:1518`).
fn switchable_node() -> serde_json::Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 13, "name": "Deadly Swarm", "kind": "notable", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": ["+10 to maximum Life"],
        "grant_passive_points": 0,
        "options": {
            "Sorceress": { "name": "Spirit Pact", "stats": ["+30 to Spirit"] },
            "Druid": { "name": "Natural Essence", "stats": ["+99 to Spirit"] },
            "Chronomancer": { "name": "Time Pact", "stats": ["+45 to Spirit"] }
        }
    })
}

/// Multiple-choice variant node with two variants (`isMultipleChoiceVariant`).
fn variant_node() -> serde_json::Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": 30, "name": "Bannerlord", "kind": "notable", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0,
        "variants": [
            {"effect_id": 101, "name": "Bannerlord of the Vaal", "stats": ["+20 to Spirit"]},
            {"effect_id": 102, "name": "Bannerlord of the Karui", "stats": ["+40 to Spirit"]}
        ]
    })
}

/// Node that needs a variant of node 30 (`variantRequirement`).
fn variant_requirement(id: u32, name: &str, effect: Option<u32>, stat: &str) -> serde_json::Value {
    json!({
        "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
        "id": id, "name": name, "kind": "notable", "ascendancy_name": null,
        "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
        "out_edges": [], "in_edges": [], "stats": [stat], "grant_passive_points": 0,
        "variant_requirement": {"node_id": 30, "effect_id": effect}
    })
}

/// Game data with one body armor base and no gems.
fn data() -> Result<GameDataBundle, String> {
    let bundle = pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [{
            "implicit_mod_types": [],
            "name": "Test Robe", "item_type": "Body Armour", "tags": [], "req_level": 1,
            "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "armour": {
                "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
                "energy_shield_min": 100, "energy_shield_max": 100, "ward_min": 0,
                "ward_max": 0, "block_chance": 0, "movement_penalty": 0
            }
        }],
        "gems": [], "skills": []
    }));
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

/// Builds a document from build attributes and inner XML.
fn build(
    level: u32,
    nodes: &str,
    attribute_override: &str,
    items: &str,
    config: &str,
) -> Result<BuildDocument, String> {
    let xml = format!(
        r#"<PathOfBuilding2>
  <Build level="{level}" className="Sorceress" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="7" nodes="{nodes}">
    <Overrides>{attribute_override}</Overrides></Spec></Tree>
  <Items activeItemSet="1">{items}</Items>
  <Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config>
</PathOfBuilding2>"#
    );
    BuildDocument::parse(&xml).map_err(|e| e.to_string())
}

fn run(doc: &BuildDocument) -> Result<CalcOutput, String> {
    Ok(calculate_build(doc, &tree()?, &data()?, &constants()?)
        .map_err(|e| e.to_string())?
        .output)
}

/// Constants with a flat monster accuracy table.
fn constants() -> Result<Poe2Constants, String> {
    pob_fixtures::poe2_constants_with(json!({
        "monster_tables": {"monsterAccuracyTable": [8000.0]}
    }))
    .map_err(|e| e.to_string())
}

fn num(out: &CalcOutput, name: &str) -> f64 {
    out.number(name).unwrap_or(f64::NAN)
}

#[test]
fn class_base_stats_and_level_scaling() -> Result<(), String> {
    let out = run(&build(1, "1", "", "", "")?)?;
    assert_eq!(num(&out, "Str"), 7.0);
    assert_eq!(num(&out, "Dex"), 7.0);
    assert_eq!(num(&out, "Int"), 15.0);
    // Life: 12 * 1 + 16 + 2 per Str. Mana: 4 * 1 + 30 + 2 per Int.
    assert_eq!(num(&out, "Life"), 12.0 + 16.0 + 14.0);
    assert_eq!(num(&out, "Mana"), 4.0 + 30.0 + 30.0);
    let out = run(&build(100, "1", "", "", "")?)?;
    assert_eq!(num(&out, "Life"), 1200.0 + 16.0 + 14.0);
    assert_eq!(num(&out, "Mana"), 400.0 + 30.0 + 30.0);
    let out = run(&build(250, "1", "", "", "")?)?;
    assert_eq!(
        num(&out, "Life"),
        1200.0 + 16.0 + 14.0,
        "level is clamped to 100"
    );
    Ok(())
}

#[test]
fn base_life_and_mana_come_from_the_class_row_of_the_characters_table() -> Result<(), String> {
    let mut constants = constants()?;
    let mut sorceress = constants.characters.get(7).cloned().ok_or("no Sorceress")?;
    (sorceress.base_max_life, sorceress.base_max_mana) = (100, 50);
    constants.characters = CharacterClasses::try_from(vec![sorceress])?;
    let doc = build(1, "1", "", "", "")?;
    let out = calculate_build(&doc, &tree()?, &data()?, &constants)
        .map_err(|e| e.to_string())?
        .output;
    assert_eq!(num(&out, "Life"), 12.0 + 100.0 + 14.0);
    assert_eq!(num(&out, "Mana"), 4.0 + 50.0 + 30.0);
    Ok(())
}

#[test]
fn a_build_without_a_known_class_returns_unknown_class() -> Result<(), String> {
    let tree = tree()?;
    let data = data()?;
    let constants = constants()?;

    let no_class = BuildDocument::parse("<PathOfBuilding2><Build level=\"1\"/></PathOfBuilding2>")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        calculate_build(&no_class, &tree, &data, &constants).err(),
        Some(CalcError::UnknownClass)
    );

    let mut empty_tree = tree.clone();
    empty_tree.classes.clear();
    let doc = build(1, "1", "", "", "")?;
    assert_eq!(
        calculate_build(&doc, &empty_tree, &data, &constants).err(),
        Some(CalcError::UnknownClass)
    );

    let mut without_sorceress = constants;
    let marauder = without_sorceress
        .characters
        .get(0)
        .cloned()
        .ok_or("no Marauder")?;
    without_sorceress.characters = CharacterClasses::try_from(vec![marauder])?;
    assert_eq!(
        calculate_build(&doc, &tree, &data, &without_sorceress).err(),
        Some(CalcError::UnknownClass)
    );
    Ok(())
}

#[test]
fn passive_nodes_and_attribute_override() -> Result<(), String> {
    let overrides = r#"<AttributeOverride strNodes="3" dexNodes="" intNodes="4"/>"#;
    let out = run(&build(1, "1,2,3,4", overrides, "", "")?)?;
    assert_eq!(num(&out, "Str"), 12.0);
    assert_eq!(num(&out, "Int"), 20.0);
    // (28 base + 10 node + 24 from Str) * 1.2
    assert_eq!(num(&out, "Life"), ((28.0 + 10.0 + 24.0) * 1.2_f64).round());
    let without = run(&build(1, "1,3,4", "", "", "")?)?;
    assert_eq!(
        num(&without, "Str"),
        7.0,
        "an attribute node without override has no effect"
    );
    Ok(())
}

#[test]
fn resistances_cap_and_overcap() -> Result<(), String> {
    let out = run(&build(1, "1,5,6", "", "", "")?)?;
    assert_eq!(num(&out, "FireResist"), -30.0);
    assert_eq!(num(&out, "ColdResist"), -20.0);
    assert_eq!(num(&out, "ChaosResist"), 0.0);
    let config = r#"<Input name="resistancePenalty" number="0"/>"#;
    let out = run(&build(1, "1,5,6", "", "", config)?)?;
    assert_eq!(num(&out, "FireResist"), 30.0);
    assert_eq!(num(&out, "ColdResistOverCap"), 0.0);
    let config = r#"<Input name="resistancePenalty" number="50"/>"#;
    let out = run(&build(1, "1,5,6", "", "", config)?)?;
    assert_eq!(num(&out, "ColdResist"), 75.0);
    assert_eq!(num(&out, "ColdResistTotal"), 90.0);
    assert_eq!(num(&out, "ColdResistOverCap"), 15.0);
    assert_eq!(num(&out, "FireResistOverCap"), 5.0);
    Ok(())
}

#[test]
fn tree_evasion_total_ignores_conditions_set_by_the_config() -> Result<(), String> {
    // Upstream sets the config conditions as `Config` flags, which a `Tree` source query skips.
    let config = r#"<Input name="conditionDodgeRolledRecently" boolean="true"/>"#;
    let out = run(&build(1, "1,14", "", "", config)?)?;
    assert_eq!(num(&out, "Spec:EvasionInc"), 25.0);
    Ok(())
}

#[test]
fn maximum_life_is_one_overrides_life() -> Result<(), String> {
    // `ModCache.lua:8574` parses the line as a Life override, not as `ChaosInoculation`.
    let out = run(&build(50, "1,2,7", "", "", "")?)?;
    assert_eq!(num(&out, "Life"), 1.0);
    assert_eq!(out.flag("LifeHasOverride"), Some(true));
    Ok(())
}

#[test]
fn spirit_comes_from_tree_and_items() -> Result<(), String> {
    // Without a source the pool is 0.
    let out = run(&build(1, "1", "", "", "")?)?;
    assert_eq!(num(&out, "Spirit"), 0.0);
    let out = run(&build(1, "1,8", "", "", "")?)?;
    assert_eq!(num(&out, "Spirit"), 30.0);
    let scepter = r#"<Item id="1">
Rarity: RARE
Test Sceptre
Sceptre
Spirit: 100
Implicit: 0
+10 to Spirit
</Item>"#;
    let slots = r#"<ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>"#;
    let out = run(&build(1, "1", "", &format!("{scepter}{slots}"), "")?)?;
    assert_eq!(
        num(&out, "Spirit"),
        100.0,
        "the header value includes the local Spirit mod"
    );
    Ok(())
}

#[test]
fn spirit_is_rounded_to_the_nearest_integer() -> Result<(), String> {
    let config = r#"<Input name="customMods" string="15% increased Spirit"/>"#;
    let out = run(&build(1, "1,8", "", "", config)?)?;
    assert_eq!(num(&out, "Spirit"), 35.0, "30 * 1.15 = 34.5 rounds up");
    Ok(())
}

#[test]
fn ailment_threshold_gains_a_share_of_evasion_rating() -> Result<(), String> {
    let run_with = |mods: &str| -> Result<CalcOutput, String> {
        let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
        run(&build(1, "1", "", "", &config)?)
    };
    let without_share = run_with("+100 to Evasion Rating")?;
    let with_share = run_with(
        "+100 to Evasion Rating&#10;Gain 50% of Evasion Rating as extra Ailment Threshold",
    )?;
    let evasion = num(&with_share, "Evasion");
    assert!(evasion > 100.0);
    let gained = num(&with_share, "AilmentThreshold") - num(&without_share, "AilmentThreshold");
    // Evasion output is rounded, the threshold share uses the same rounded value.
    assert!(
        (gained - evasion / 2.0).abs() <= 0.5,
        "{gained} vs {evasion}"
    );
    Ok(())
}

#[test]
fn item_local_and_global_defenses() -> Result<(), String> {
    let robe = r#"<Item id="1">
Rarity: RARE
Test Robe
Test Robe
Quality: 20
Implicit: 0
+50 to maximum Energy Shield
100% increased Energy Shield
+20% to Fire Resistance
</Item>"#;
    let ring = r#"<Item id="2">
Rarity: RARE
Test Ring
Ring
Implicit: 0
+30 to maximum Energy Shield
10% increased maximum Energy Shield
</Item>"#;
    let slots = r#"<ItemSet id="1"><Slot name="Body Armour" itemId="1"/><Slot name="Ring 1" itemId="2"/></ItemSet>"#;
    let out = run(&build(1, "1", "", &format!("{robe}{ring}{slots}"), "")?)?;
    // Robe: (100 base + 50) * 2.0 * 1.2 quality = 360. Global: (360 + 30) * 1.1 = 429.
    assert_eq!(num(&out, "Gear:EnergyShield"), 360.0);
    assert_eq!(num(&out, "EnergyShield"), 429.0);
    assert_eq!(num(&out, "FireResist"), -40.0);
    Ok(())
}

/// Level 1 character with the robe of the item test in the body armor slot.
fn with_robe(nodes: &str, extra_items: &str, extra_slots: &str) -> Result<BuildDocument, String> {
    let robe = r#"<Item id="1">
Rarity: RARE
Test Robe
Test Robe
Implicit: 0
</Item>"#;
    let slots =
        format!(r#"<ItemSet id="1"><Slot name="Body Armour" itemId="1"/>{extra_slots}</ItemSet>"#);
    build(1, nodes, "", &format!("{robe}{extra_items}{slots}"), "")
}

#[test]
fn removes_all_mana_sets_mana_to_zero() -> Result<(), String> {
    let out = run(&build(1, "1,9", "", "", "")?)?;
    assert_eq!(num(&out, "Mana"), 0.0);
    Ok(())
}

#[test]
fn life_converts_to_energy_shield() -> Result<(), String> {
    let out = run(&build(1, "1,10", "", "", "")?)?;
    // Life base 28 + 14 from Str. Half of it moves to energy shield.
    assert_eq!(num(&out, "Life"), 21.0);
    assert_eq!(num(&out, "EnergyShield"), 21.0);
    Ok(())
}

#[test]
fn energy_shield_converts_to_mana() -> Result<(), String> {
    let out = run(&with_robe("1,11", "", "")?)?;
    // Mana base 34 + 30 from Int, plus the 100 energy shield of the robe.
    assert_eq!(num(&out, "EnergyShield"), 0.0);
    assert_eq!(num(&out, "Mana"), 164.0);
    Ok(())
}

#[test]
fn increase_from_equipped_body_armor_uses_the_slot() -> Result<(), String> {
    let out = run(&with_robe("1,12", "", "")?)?;
    assert_eq!(num(&out, "EnergyShield"), 150.0);
    Ok(())
}

#[test]
fn maximum_hit_and_effective_hit_pool_without_armor() -> Result<(), String> {
    let out = run(&build(1, "1", "", "", "")?)?;
    let life = num(&out, "Life");
    assert_eq!(num(&out, "PhysicalDamageReduction"), 0.0);
    assert_eq!(num(&out, "PhysicalMaximumHitTaken"), life);
    assert_eq!(num(&out, "ChaosMaximumHitTaken"), life);
    // Fire resistance is -60%, so the hit multiplier is 1.6.
    assert_eq!(num(&out, "FireMaximumHitTaken"), (life / 1.6).round());
    // Evasion 7 against accuracy 8000: monsters always hit.
    assert_eq!(num(&out, "MeleeEvadeChance"), 0.0);
    let crit = 1.0 + 5.0 / 100.0 * 0.3;
    let taken = 965.0 * crit * (1.0 + 3.0 * 1.6) + 386.0 * crit;
    assert!((num(&out, "TotalEHP") - life / taken * 4246.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn armor_reduces_physical_hits() -> Result<(), String> {
    let ring = r#"<Item id="2">
Rarity: RARE
Test Ring
Ring
Implicit: 0
+500 to Armour
</Item>"#;
    let slots = r#"<Slot name="Ring 1" itemId="2"/>"#;
    let out = run(&with_robe("1", ring, slots)?)?;
    assert_eq!(num(&out, "Armour"), 500.0);
    // 500 / (500 + 10 * 965 * 1.015) = 4.86%
    assert_eq!(num(&out, "PhysicalDamageReduction"), 5.0);
    assert!(num(&out, "PhysicalMaximumHitTaken") > num(&out, "PhysicalTotalHitPool"));
    Ok(())
}

/// Rune lines scale with `increased effect of Socketed Augment Items`. Other lines do not.
#[test]
fn socketed_item_effect_scales_rune_lines_only() -> Result<(), String> {
    let robe = r#"<Item id="1">
Rarity: RARE
Test Robe
Test Robe
Sockets: S
Rune: Greater Iron Rune
Implicits: 2
{enchant}{rune}+10 to Strength
{enchant}+7 to Dexterity
100% increased effect of Socketed Augment Items
</Item>"#;
    let slots = r#"<ItemSet id="1"><Slot name="Body Armour" itemId="1"/></ItemSet>"#;
    let out = run(&build(1, "1", "", &format!("{robe}{slots}"), "")?)?;
    // Class base 7 Strength, 10 from the rune doubled. Class base 7 Dexterity plus 7 unscaled.
    assert_eq!(num(&out, "Str"), 27.0);
    assert_eq!(num(&out, "Dex"), 14.0);
    Ok(())
}

#[test]
fn chaos_immunity_gives_an_infinite_chaos_max_hit() -> Result<(), String> {
    let config =
        r#"<Input name="customMods" string="Maximum Life becomes 1, Immune to Chaos Damage"/>"#;
    let out = run(&build(1, "1", "", "", config)?)?;
    assert_eq!(out.flag("ChaosInoculation"), Some(true));
    assert_eq!(out.number("ChaosMaximumHitTaken"), Some(f64::INFINITY));
    assert!(num(&out, "TotalEHP").is_finite());
    Ok(())
}

#[test]
fn enabled_custom_modifier_blocks_feed_the_calculation() -> Result<(), String> {
    let strength = |config: &str| -> Result<f64, String> {
        Ok(num(&run(&build(1, "1", "", "", config)?)?, "Str"))
    };
    let base = strength("")?;
    let legacy = r#"<Input name="customMods" string="+100 to Strength"/>"#;
    let on = r#"<CustomModifierBlock title="Rings">+20 to Strength</CustomModifierBlock>"#;
    let on2 = r"<CustomModifierBlock>+3 to Strength</CustomModifierBlock>";
    let off =
        r#"<CustomModifierBlock title="Old" enabled="false">+50 to Strength</CustomModifierBlock>"#;
    assert_eq!(strength(legacy)?, base + 100.0);
    // Enabled block text replaces the legacy input and joins with a newline.
    assert_eq!(strength(&format!("{legacy}{on}{off}{on2}"))?, base + 23.0);
    // Any CustomModifierBlock suppresses the legacy input, even if all blocks are disabled.
    assert_eq!(strength(&format!("{legacy}{off}"))?, base);
    assert_eq!(strength(off)?, base);
    Ok(())
}
