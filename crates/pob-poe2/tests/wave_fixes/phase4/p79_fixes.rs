//! Regression tests for the wave 16 and 17 review fixes: radius upgrades, variable rings, abyss
//! conquest, and the gem corruption condition. The `GemCorruptionLevel` modifier has a unit test
//! in `calc/skill/supports.rs`.

use serde_json::{Value, json};

use super::super::wave7_helpers::num;
use super::skill_base_mods::base_mod;
use crate::common::{calc_jewel_build, eval_build, fire_spell};

/// One node of the test tree: `(id, name, kind, stat, x)`. The jewel socket is node 2 at the
/// origin. Every node is allocated.
type TestNode = (u32, &'static str, &'static str, &'static str, f64);

fn calc(
    nodes: &[TestNode],
    jewel_lines: &str,
    radius: &str,
) -> Result<pob_poe2::calc::CalcResult, String> {
    let mut groups = vec![json!({"id":1,"x":0.0,"y":0.0,"orbits":[0],"nodes":[1,2]})];
    let mut tree_nodes = vec![
        json!({"id":1,"name":"R","kind":"class_start","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0}),
        json!({"id":2,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0}),
    ];
    for &(id, name, kind, stat, x) in nodes {
        groups.push(json!({"id":id,"x":x,"y":0.0,"orbits":[0],"nodes":[id]}));
        tree_nodes.push(json!({"id":id,"name":name,"kind":kind,"stats":[stat],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":id,"orbit":0,"orbit_index":0}));
    }
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(json!({
        "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":groups,"nodes":tree_nodes,
        "classes":[{"id":7,"name":"Sorceress","start_node":1,"ascendancies":[],"base_str":7,"base_dex":7,"base_int":15}]
    }))
    .map_err(|e| e.to_string())?;
    let allocated = nodes
        .iter()
        .map(|n| n.0.to_string())
        .chain(["2".to_owned()])
        .collect::<Vec<_>>()
        .join(",");
    calc_jewel_build(&tree, &allocated, jewel_lines, radius)
}

fn strength(nodes: &[TestNode], lines: &str, radius: &str) -> Result<f64, String> {
    calc(nodes, lines, radius)?
        .output
        .number("Str")
        .ok_or_else(|| "Str is missing".to_owned())
}

const GRANT: &str = "Small Passive Skills in Radius also grant +5 to Strength";

#[test]
fn p79_upgrades_radius_overrides_the_label_without_a_warning() -> Result<(), String> {
    // Small reaches 1200, Medium reaches 1380.
    let nodes = [(3, "Far", "normal", "+10 to Dexterity", 1300.0)];
    assert_eq!(strength(&nodes, GRANT, "Small")?, 7.0);
    let lines = format!("{GRANT}\nUpgrades Radius to Medium");
    let result = calc(&nodes, &lines, "Small")?;
    assert_eq!(result.output.number("Str"), Some(12.0));
    assert!(
        !result.warnings.iter().any(|w| w.contains("pgrades Radius")),
        "{:?}",
        result.warnings
    );
    Ok(())
}

#[test]
fn p79_variable_ring_has_an_inner_radius() -> Result<(), String> {
    // Very Small ring: 650..950, scaled by 1.2 to 780..1140.
    let nodes = [
        (3, "Inner", "normal", "+10 to Dexterity", 100.0),
        (4, "Ring", "normal", "+10 to Dexterity", 900.0),
        (5, "Outer", "normal", "+10 to Dexterity", 1300.0),
    ];
    let lines = format!("{GRANT}\nOnly affects Passives in Very Small Ring");
    assert_eq!(strength(&nodes, &lines, "Variable")?, 12.0);
    assert_eq!(strength(&nodes, GRANT, "Variable")?, 7.0);
    Ok(())
}

const CONQUEST: &str = "Glorifying the defilement of 1000 souls in tribute to Amanamu\nPassives in radius are Conquered by the Abyssals";

#[test]
fn p79_abyss_conquest_replaces_keystones() -> Result<(), String> {
    let nodes = [(3, "Some Keystone", "keystone", "+10 to Strength", 100.0)];
    assert_eq!(strength(&nodes, "", "Small")?, 17.0);
    assert_eq!(strength(&nodes, CONQUEST, "Small")?, 7.0);
    Ok(())
}

const KALGUUR: &str = "Remembrancing 1765 songworthy deeds by the line of Vorana\nPassives in radius are Conquered by the Kalguur";

#[test]
fn p85_kalguur_conquest_replaces_only_keystones() -> Result<(), String> {
    let keystone = [(3, "Some Keystone", "keystone", "+10 to Strength", 100.0)];
    let plain = [(3, "Plain", "normal", "+10 to Strength", 100.0)];
    assert_eq!(strength(&keystone, KALGUUR, "Small")?, 7.0);
    // Unlike the abyss, the Kalguur leave small nodes alone (`PassiveSpec.lua:1706-1713`).
    assert_eq!(strength(&plain, KALGUUR, "Small")?, 17.0);
    Ok(())
}

#[test]
fn p85_maximum_life_is_one_overrides_life() {
    use pob_core::mod_db::ModType;
    use pob_poe2::mod_parser::parse_mod;

    let result = parse_mod("Maximum Life is 1");
    assert!(result.is_complete());
    assert_eq!(result.mods[0].name, "Life");
    assert_eq!(result.mods[0].mod_type, ModType::Override);
}

#[test]
fn p79_abyss_conquest_tests_the_node_name_for_attributes() -> Result<(), String> {
    let named = [(3, "Strength", "normal", "+10 to Strength", 100.0)];
    let other = [(3, "Plain", "normal", "+10 to Strength", 100.0)];
    // Attribute nodes keep their stats and gain `+3 to Tribute`. Others are replaced.
    assert_eq!(strength(&named, CONQUEST, "Small")?, 17.0);
    assert_eq!(strength(&other, CONQUEST, "Small")?, 7.0);
    Ok(())
}

fn corrupted_hit(boost: &Value, gem_attrs: &str) -> Result<f64, String> {
    let mut skill = fire_spell("Corrupt", 100.0, 100.0);
    skill["stat_sets"][0]["base_mods"] = json!([boost]);
    let block = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Corrupt" skillId="Corrupt" level="1" {gem_attrs} enabled="true"/></Skill>"#
    );
    num(
        &eval_build(&json!([skill]), &json!([]), "", &block, "")?,
        "AverageHit",
    )
}

fn increased_fire(tag: &Value) -> Value {
    let mut m = base_mod("FireDamage", "INC", 10.0);
    m["tags"] = json!([tag]);
    m
}

#[test]
fn p79_corrupted_gem_sets_the_corrupted_condition() -> Result<(), String> {
    let boost =
        increased_fire(&json!({ "type": "Condition", "var": "GemCorrupted", "neg": false }));
    let plain = corrupted_hit(&boost, "")?;
    let corrupted = corrupted_hit(&boost, r#"corrupted="true""#)?;
    assert!(
        (corrupted / plain - 1.1).abs() < 1e-9,
        "{plain} {corrupted}"
    );
    Ok(())
}

#[test]
fn p79_parses_arrow_speed_and_the_bow_damage_flag() {
    use pob_core::mod_db::{KeywordFlags, ModType, ModValue};
    use pob_poe2::mod_parser::parse_mod;

    let arrow = parse_mod("29% increased Arrow Speed");
    assert!(arrow.is_complete());
    assert_eq!(arrow.mods[0].name, "ProjectileSpeed");
    assert_eq!(arrow.mods[0].mod_type, ModType::Inc);
    assert_eq!(arrow.mods[0].value, ModValue::Number(29.0));
    assert_eq!(arrow.mods[0].keyword_flags, KeywordFlags::ARROW);

    let flag =
        parse_mod("Increases and Reductions to Projectile Speed also apply to Damage with Bows");
    assert!(flag.is_complete());
    assert_eq!(flag.mods[0].name, "ProjectileSpeedAppliesToBowDamage");
}

#[test]
fn p79_parses_rare_or_unique_and_blinded_enemy_damage() {
    use pob_poe2::mod_parser::parse_mod;

    for line in [
        "30% increased Attack Damage against Rare or Unique Enemies",
        "25% increased Damage with Hits against Blinded Enemies",
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert!(
            result.mods.iter().all(|m| m.tags.len() == 1),
            "{line}: {:?}",
            result.mods
        );
    }
}

#[test]
fn p79_parses_elemental_ailment_and_extra_element_wordings() {
    use pob_core::mod_db::ModType;
    use pob_poe2::mod_parser::parse_mod;

    let ailments = parse_mod("20% increased Damage for each type of Elemental Ailment on Enemy");
    assert!(ailments.is_complete());
    assert_eq!(ailments.mods.len(), 5);
    assert!(
        ailments
            .mods
            .iter()
            .all(|m| m.mod_type == ModType::Inc && m.name == "Damage")
    );

    let extra = parse_mod("Gain 5% of Damage as Extra Damage of all Elements");
    let names: Vec<_> = extra.mods.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "DamageGainAsLightning",
            "DamageGainAsCold",
            "DamageGainAsFire"
        ]
    );

    for line in [
        "12% increased Attack Cold Damage",
        "25% increased Damage during any Flask Effect",
        "12% increased Damage while affected by a Herald",
    ] {
        assert!(parse_mod(line).is_complete(), "{line}");
    }
}
