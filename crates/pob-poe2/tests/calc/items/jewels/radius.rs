//! Radius jewels and corrupted gem conditions.

use pob_data_gen::tree::PassiveTreeData;
use serde_json::{Value, json};

use crate::common::builders::{num, sorceress_class};
use crate::common::{
    calc_jewel_build, eval_build, fire_spell, jewel_build, skill_def, standard_constants,
};
use crate::skills::skill_base_mods::base_mod;

/// One node of the test tree: `(id, name, kind, stat, x)`. The jewel socket is node 2 at the
/// origin. Every node without the name [`UNALLOCATED`] is allocated.
type TestNode = (u32, &'static str, &'static str, &'static str, f64);

const UNALLOCATED: &str = "Unallocated";

/// The test tree with `nodes`, and the allocated nodes.
fn test_tree(nodes: &[TestNode]) -> Result<(PassiveTreeData, String), String> {
    let mut groups = vec![json!({"id":1,"x":0.0,"y":0.0,"orbits":[0],"nodes":[1,2]})];
    let mut tree_nodes = vec![
        json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"class_start","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0}),
        json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":2,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0}),
    ];
    for &(id, name, kind, stat, x) in nodes {
        groups.push(json!({"id":id,"x":x,"y":0.0,"orbits":[0],"nodes":[id]}));
        tree_nodes.push(json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":id,"name":name,"kind":kind,"stats":[stat],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":id,"orbit":0,"orbit_index":0}));
    }
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "game":"poe2","tree_version":"0_5","upstream_commit":"t","groups":groups,"nodes":tree_nodes,
        "classes":[sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    let allocated = nodes
        .iter()
        .filter(|node| node.1 != UNALLOCATED)
        .map(|n| n.0.to_string())
        .chain(["2".to_owned()])
        .collect::<Vec<_>>()
        .join(",");
    Ok((tree, allocated))
}

fn calc(
    nodes: &[TestNode],
    jewel_lines: &str,
    radius: &str,
) -> Result<pob_poe2::calc::CalcResult, String> {
    let (tree, allocated) = test_tree(nodes)?;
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
fn upgrades_radius_overrides_the_label_without_a_warning() -> Result<(), String> {
    // Small reaches 840 (1000 * 0.84), Medium reaches 966 (1150 * 0.84).
    let nodes = [(3, "Far", "normal", "+10 to Dexterity", 900.0)];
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
fn radius_uses_exported_distance_multiplier() -> Result<(), String> {
    // Small is 1000 * 0.84 = 840. A node at 840 is inside; a node just outside (841, inside the
    // old 1.2 multiplier reach of 1200) is not.
    let inside = [(3, "Edge", "normal", "+10 to Dexterity", 840.0)];
    let outside = [(3, "Outside", "normal", "+10 to Dexterity", 841.0)];
    assert_eq!(strength(&inside, GRANT, "Small")?, 12.0);
    assert_eq!(strength(&outside, GRANT, "Small")?, 7.0);

    // Changing the bundle's exported jewel_radii changes radius membership directly.
    let (tree, allocated) = test_tree(&outside)?;
    let doc = jewel_build(&allocated, GRANT, "Small", "")?;
    let data: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2",
            "upstream_commit": "t",
            "jewel_radii": [{"label": "Small", "size": "Small", "inner": 0.0, "outer": 900.0, "color": "#bb6600",
                "increased_percent": null}]
        })))
        .map_err(|e| e.to_string())?;
    let widened = crate::calculate_build(&doc, &tree, &data, &crate::constants()?)
        .map_err(|e| e.to_string())?;
    assert_eq!(widened.output.number("Str"), Some(12.0));
    Ok(())
}

#[test]
fn jewel_can_grant_the_unallocated_small_nodes() -> Result<(), String> {
    let nodes = [
        (3, "Near", "normal", "+10 to Strength", 100.0),
        (4, UNALLOCATED, "normal", "+100 to Strength", 200.0),
        (5, UNALLOCATED, "notable", "+1000 to Strength", 300.0),
        (6, UNALLOCATED, "normal", "+1000 to Strength", 3000.0),
    ];
    let line = "Grants all bonuses of Unallocated Small Passive Skills in Radius";
    assert_eq!(strength(&nodes, "", "Small")?, 17.0);
    assert_eq!(strength(&nodes, line, "Small")?, 117.0);
    Ok(())
}

#[test]
fn variable_ring_has_an_inner_radius() -> Result<(), String> {
    // Very Small ring: 650..950, scaled by 0.84 to 546..798.
    let nodes = [
        (3, "Inner", "normal", "+10 to Dexterity", 100.0),
        (4, "Ring", "normal", "+10 to Dexterity", 700.0),
        (5, "Outer", "normal", "+10 to Dexterity", 900.0),
    ];
    let lines = format!("{GRANT}\nOnly affects Passives in Very Small Ring");
    assert_eq!(strength(&nodes, &lines, "Variable")?, 12.0);
    assert_eq!(strength(&nodes, GRANT, "Variable")?, 7.0);
    Ok(())
}

#[test]
fn sums_increased_and_reduced_small_passive_skill_effects_from_radius_jewels() -> Result<(), String>
{
    let nodes = [(3, "SmallStr", "normal", "+100 to Strength", 100.0)];
    // Base Sorceress Strength is 7; 100 * (1 + (50 - 20 + 10) / 100) = 140 -> 147.
    let net_inc = "50% increased Effect of Small Passive Skills in Radius\n\
                   20% reduced Effect of Small Passive Skills in Radius\n\
                   10% increased Effect of Small Passive Skills in Radius";
    assert_eq!(strength(&nodes, net_inc, "Large")?, 147.0);
    // 100 * (1 + (10 - 30) / 100) = 80 -> 87.
    let net_red = "10% increased Effect of Small Passive Skills in Radius\n\
                   30% reduced Effect of Small Passive Skills in Radius";
    assert_eq!(strength(&nodes, net_red, "Large")?, 87.0);
    // Unsupported prefix must not match an effect line.
    let junk = "Unsupported line 20% increased Effect of Small Passive Skills in Radius";
    assert_eq!(strength(&nodes, junk, "Large")?, 107.0);
    Ok(())
}

#[test]
fn maximum_life_is_one_overrides_life() {
    use crate::parse_mod;
    use pob_core::mod_db::ModType;

    let result = parse_mod("Maximum Life is 1");
    assert!(result.is_complete());
    assert_eq!(result.mods[0].name, "Life");
    assert_eq!(result.mods[0].mod_type, ModType::Override);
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
fn corrupted_gem_sets_the_corrupted_condition() -> Result<(), String> {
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
fn parses_arrow_speed_and_the_bow_damage_flag() {
    use crate::parse_mod;
    use pob_core::mod_db::{KeywordFlags, ModType, ModValue};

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
fn parses_rare_or_unique_and_blinded_enemy_damage() {
    use crate::parse_mod;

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
fn parses_elemental_ailment_and_extra_element_wordings() {
    use crate::parse_mod;
    use pob_core::mod_db::ModType;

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

/// Str, the outer radius, whether the radius is increased, and the nodes in the radius.
type TimeLostCase = (f64, f64, bool, Vec<u32>);

#[test]
fn baryanic_leylines_upgrades_only_non_unique_time_lost_jewel_radius() -> Result<(), String> {
    use crate::parse_mod;
    use crate::{calculate_build, passive_tree_annotations};
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{ModType, ModValue};

    let parsed = parse_mod("Non-Unique Time-Lost Jewels have 40% increased radius");
    assert!(parsed.is_complete());
    assert_eq!(parsed.mods[0].name, "NonUniqueTimeLostJewelRadius");
    assert_eq!(parsed.mods[0].mod_type, ModType::Inc);
    assert_eq!(parsed.mods[0].value, ModValue::Number(40.0));

    // Small base reaches 840 (1000 * 0.84); +40% reaches 1176 (1400 * 0.84).
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "game":"poe2","tree_version":"0_5","upstream_commit":"t",
        "groups":[
            {"id":1,"x":0.0,"y":0.0,"orbits":[0],"nodes":[1,2]},
            {"id":3,"x":1000.0,"y":0.0,"orbits":[0],"nodes":[3]},
            {"id":4,"x":4000.0,"y":0.0,"orbits":[0],"nodes":[4]}
        ],
        "nodes":[
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":1,"name":"R","kind":"class_start","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":2,"name":"Jewel Socket","kind":"jewel_socket","stats":[],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":1,"orbit":0,"orbit_index":0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":3,"name":"Far","kind":"normal","stats":["+10 to Dexterity"],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":3,"orbit":0,"orbit_index":0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id":4,"name":"Baryanic Leylines","kind":"notable","ascendancy_name":"Disciple of Varashta","stats":["Non-Unique Time-Lost Jewels have 40% increased radius"],"in_edges":[],"out_edges":[],"grant_passive_points":0,"group_id":4,"orbit":0,"orbit_index":0}
        ],
        "classes":[sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    // `increase` is the client percent of the increased discs.
    let bundle = |increase: u32| -> Result<pob_data_gen::game_data::GameDataBundle, String> {
        let mut radii = pob_fixtures::jewel_radii(pob_core::Game::Poe2);
        for radius in radii.as_array_mut().into_iter().flatten() {
            if !radius["increased_percent"].is_null() {
                radius["increased_percent"] = json!(increase);
            }
        }
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game":"poe2","upstream_commit":"t","gems":[],"skills":[],"uniques":[],"rares":[],
            "jewel_radii": radii,
            "bases":[{"implicit_mod_types": [], "name":"Time-Lost Emerald","item_type":"Jewel","sub_type":"Radius","req_level":0,"req_str":0,"req_dex":0,"req_int":0,"hidden":false, "granted_skills_have_no_reservation": false,"tags":["jewel","radius_jewel"]}]
        })))
        .map_err(|e| e.to_string())
    };
    let data = bundle(40)?;

    let jewel_doc = |nodes_csv: &str, rarity: &str| -> Result<BuildDocument, String> {
        let xml = format!(
            r#"<PathOfBuilding2><Build level="1" className="Sorceress" mainSocketGroup="1"/>
            <Tree activeSpec="1"><Spec treeVersion="0_5" nodes="{nodes_csv}"><Sockets><Socket nodeId="2" itemId="1"/></Sockets></Spec></Tree>
            <Items activeItemSet="1"><Item id="1">Rarity: {rarity}
Test Jewel
Time-Lost Emerald
Radius: Small
{GRANT}
</Item><ItemSet id="1"/></Items>
            <Skills activeSkillSet="1"><SkillSet id="1"/></Skills><Config activeConfigSet="1"><ConfigSet id="1"/></Config></PathOfBuilding2>"#
        );
        BuildDocument::parse(&xml).map_err(|e| e.to_string())
    };
    let eval_case = |nodes_csv: &str, rarity: &str| -> Result<TimeLostCase, String> {
        let doc = jewel_doc(nodes_csv, rarity)?;
        let res =
            calculate_build(&doc, &tree, &data, &crate::constants()?).map_err(|e| e.to_string())?;
        let str_val = res.output.number("Str").ok_or("Str is missing")?;
        let ann = passive_tree_annotations(&doc, &tree, &data);
        let ring = ann.jewel_radii.first().ok_or("missing jewel radius")?;
        Ok((
            str_val,
            ring.outer_radius,
            ring.increased,
            ring.affected_nodes.clone(),
        ))
    };

    // Rare Time-Lost without Baryanic Leylines: base Small (840), node 3 out of range.
    assert_eq!(eval_case("2,3", "RARE")?, (7.0, 840.0, false, vec![1]));

    // Rare Time-Lost with Baryanic Leylines: upgraded Small +40% (1176), node 3 in range.
    assert_eq!(
        eval_case("2,3,4", "RARE")?,
        (12.0, 1176.0, true, vec![1, 3])
    );

    // Unique Time-Lost with Baryanic Leylines: stays at base Small (840).
    assert_eq!(eval_case("2,3,4", "UNIQUE")?, (7.0, 840.0, false, vec![1]));

    // When the client upgrade needs more than the 40% of the passive, the jewel keeps its disc.
    let larger = bundle(50)?;
    let ann = passive_tree_annotations(&jewel_doc("2,3,4", "RARE")?, &tree, &larger);
    let ring = ann.jewel_radii.first().ok_or("missing jewel radius")?;
    assert_eq!((ring.outer_radius, ring.increased), (840.0, false));
    Ok(())
}

/// The number of explosion gems of a build whose jewel has `jewel_lines` and an unallocated
/// notable in its radius that lets enemies explode, after upstream gives the build its groups.
fn radius_explosion_gems(jewel_lines: &str) -> Result<usize, String> {
    let nodes = [(
        3,
        UNALLOCATED,
        "notable",
        "Enemies you kill have a 10% chance to Explode, dealing a tenth of their maximum Life as Fire Damage",
        100.0,
    )];
    let (tree, allocated) = test_tree(&nodes)?;
    let doc = jewel_build(
        &allocated,
        jewel_lines,
        "Small",
        r#"<Skill enabled="true"/>"#,
    )?;
    let explode = skill_def("EnemyExplode", None, &["Damage"], &[], &json!([]));
    let data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "gems": [], "bases": [], "skills": [explode]
    })))
    .map_err(|e| e.to_string())?;
    let constants = standard_constants()?;
    let synced = crate::common::grant_groups(&doc, &tree, &data, &constants)?.unwrap_or(doc);
    Ok(synced.skill_sets[0]
        .groups
        .iter()
        .filter(|group| group.source.as_deref() == Some("Explode"))
        .map(|group| group.gems.len())
        .sum())
}

#[test]
fn an_unallocated_node_in_the_radius_of_a_jewel_lets_enemies_explode() -> Result<(), String> {
    // Upstream builds the unallocated nodes in the radius of a jewel function too, so a node with
    // `CanExplode` is a source (`CalcSetup.lua:334-338`, `:1350-1356`). Reduced from
    // `pobbin_RPEDNm2Cy5Vy`, whose Timeless jewel has Explosive Empowerment in its radius.
    assert_eq!(radius_explosion_gems(GRANT)?, 1);
    // A jewel without a radius function does not build the nodes in its radius.
    assert_eq!(radius_explosion_gems("+5 to Strength")?, 0);
    Ok(())
}
