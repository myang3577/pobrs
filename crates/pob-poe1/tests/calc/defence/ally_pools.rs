//! Ally minion life pools (`TotalMinionLife`, `TotalRadianceSentinelLife`) and finite ally
//! damage redirection in hit-pool, maximum-hit, and EHP calculations.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants};
use serde_json::json;

use crate::calc::fixtures::START_NODE;
use crate::{Node, TestResult, constants, data, item, tree};

fn ally_constants() -> Result<GameConstantsBundle, Box<dyn std::error::Error>> {
    let mut val = serde_json::to_value(constants()?)?;
    let mut ally_table = vec![100.0; 100];
    ally_table[71] = 1644.0;
    ally_table[84] = 3236.0;
    val["monster_tables"]["monsterAllyLifeTable"] = json!(ally_table);
    val["skill_stat_map"]["minion_maximum_life_+%"] = json!({
        "mods": [{"name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": {"mod": {"name": "Life", "mod_type": "INC", "value": null,
                                                "flags": 0, "keyword_flags": 0, "tags": []}}}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    val["skill_stat_map"]["active_skill_minion_life_+%_final"] = json!({
        "mods": [{"name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": {"mod": {"name": "Life", "mod_type": "MORE", "value": null,
                                                "flags": 0, "keyword_flags": 0, "tags": []}}}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    Ok(serde_json::from_value(val)?)
}

fn ally_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut val = serde_json::to_value(data()?)?;
    val["minions"] = json!({
        "AnimatedArmour": {
            "name": "Animated Guardian", "life": 5.0, "damage": 0.0, "attack_time": 1.0,
            "mod_list": []
        },
        "GuardianSentinel": {
            "name": "Sentinel of Radiance", "life": 12.0, "damage": 20.0, "attack_time": 0.83,
            "mod_list": []
        }
    });
    let skills = val["skills"].as_array_mut().ok_or("skills array")?;
    skills.push(json!({
        "id": "AnimateGuardian", "name": "Animate Guardian", "is_support": false,
        "cast_time": 0.6, "skill_types": ["CreatesMinion", "Minion", "Spell"],
        "minion_list": ["AnimatedArmour"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"level": 1, "level_requirement": 72, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "stat_keys": ["active_skill_minion_life_+%_final"],
            "constant_stats": [],
            "levels": [{"level": 1, "stat_interpolation": [1], "values": [40.0]}]
        }]
    }));
    skills.push(json!({
        "id": "SupportCompanionship", "name": "Companionship", "is_support": true,
        "skill_types": [], "require_skill_types": ["CreatesMinion"],
        "add_skill_types": [], "exclude_skill_types": ["MinionsAreUndamagable"],
        "quality_stats": [{"stat": "minion_maximum_life_+%", "per_quality": 1.0}],
        "levels": [{"level": 1, "level_requirement": 72, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "stat_keys": [],
            "constant_stats": [{
                "key": "damage_removed_from_minions_before_life_or_es_%_if_only_one_minion",
                "value": 15.0
            }],
            "stat_map": {
                "damage_removed_from_minions_before_life_or_es_%_if_only_one_minion": {
                    "mods": [{
                        "name": "takenFromMinionBeforeYou", "mod_type": "BASE", "value": null,
                        "flags": 0, "keyword_flags": 0,
                        "tags": [
                            {"type": "GlobalEffect", "effectType": "Buff", "unscalable": true},
                            {"type": "Condition", "var": "OnlyMinion"}
                        ]
                    }],
                    "groups": [], "div": null, "mult": null, "value": null,
                    "base": null, "skill_flag": null
                }
            },
            "levels": [{"level": 1, "stat_interpolation": [], "values": []}]
        }]
    }));
    skills.push(json!({
        "id": "SummonSentinelOfRadiance", "name": "Summon Sentinel of Radiance",
        "is_support": false, "cast_time": 0.75,
        "skill_types": ["CreatesMinion", "CreatesSentinelMinion", "Minion", "Spell"],
        "minion_list": ["GuardianSentinel"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"level": 20, "level_requirement": 12, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "stat_keys": [],
            "constant_stats": [{"key": "minion_actor_level_is_user_level_up_to_maximum", "value": 85.0}],
            "levels": [{"level": 20, "stat_interpolation": [], "values": []}]
        }]
    }));
    Ok(serde_json::from_value(val)?)
}

fn run_ally(
    level: u32,
    nodes: &[Node],
    alloc: &str,
    skills_xml: &str,
    items_xml: &str,
    config_xml: &str,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let xml = format!(
        "<PathOfBuilding><Build level=\"{level}\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"{alloc}\"/></Tree>\
         <Skills activeSkillSet=\"1\"><SkillSet id=\"1\">{skills_xml}</SkillSet></Skills>\
         <Items activeItemSet=\"1\">{items_xml}</Items>\
         <Config activeConfigSet=\"1\"><ConfigSet id=\"1\">{config_xml}</ConfigSet></Config>\
         </PathOfBuilding>"
    );
    Ok(calculate_build_with_constants(
        &BuildDocument::parse(&xml)?,
        &tree(nodes)?,
        &ally_data()?,
        Some(&ally_constants()?),
    )?)
}

#[test]
fn companionship_computes_animate_guardian_life_only_with_single_minion() -> TestResult {
    let ag_group = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Animate Guardian\" \
        skillId=\"AnimateGuardian\" level=\"1\" quality=\"0\" enabled=\"true\" \
        skillMinionItemSet=\"2\" count=\"1\"/><Gem nameSpec=\"Companionship\" \
        skillId=\"SupportCompanionship\" level=\"1\" quality=\"20\" enabled=\"true\" count=\"1\"/></Skill>";
    let items = format!(
        "<Item id=\"1\">{}</Item><ItemSet id=\"1\"/><ItemSet id=\"2\">\
         <Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>",
        item("Plate Vest", &["+100 to maximum Life"]),
    );
    let solo = run_ally(90, &[START_NODE], "", ag_group, &items, "")?;
    // Base (1644 * 5 = 8220) + gear (+100) = 8320; 20% inc quality * 40% more AG = 13977.6 ->
    // 13978.
    assert_eq!(solo.stat("MinionAllyDamageMitigation"), 15.0);
    assert_eq!(solo.stat("TotalMinionLife"), 13_978.0);
    let expected_pool = solo.stat("LifeRecoverable") / 0.85;
    assert!((solo.stat("PhysicalTotalHitPool") - expected_pool).abs() < 1e-6);

    // Adding a second enabled minion disables `Condition:OnlyMinion`.
    let two_minions = format!(
        "{ag_group}<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Sentinel of Radiance\" \
         skillId=\"SummonSentinelOfRadiance\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    );
    let pair = run_ally(90, &[START_NODE], "", &two_minions, &items, "")?;
    assert_eq!(pair.stat("MinionAllyDamageMitigation"), 0.0);
    assert_eq!(pair.stat("TotalMinionLife"), 0.0);
    Ok(())
}

#[test]
fn radiance_sentinel_caps_level_at_85_and_redirects_hit_damage() -> TestResult {
    let radiant = Node(
        2,
        "Radiant Crusade",
        "notable",
        &["20% of Damage from Hits is taken from your Sentinel of Radiance's Life before you"],
    );
    let skill = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Sentinel of Radiance\" \
        skillId=\"SummonSentinelOfRadiance\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let out = run_ally(
        98,
        &[START_NODE, radiant],
        "2",
        skill,
        "<ItemSet id=\"1\"/>",
        "",
    )?;
    // Level 98 character capped to 85: 3236 * 12 = 38832.
    assert_eq!(out.stat("RadianceSentinelAllyDamageMitigation"), 20.0);
    assert_eq!(out.stat("TotalRadianceSentinelLife"), 38_832.0);
    let expected_pool = out.stat("LifeRecoverable") / 0.8;
    assert!((out.stat("PhysicalTotalHitPool") - expected_pool).abs() < 1e-6);
    Ok(())
}

#[test]
fn finite_ally_pool_exhausts_instead_of_multiplying_ehp_forever() -> TestResult {
    let radiant = Node(
        2,
        "Radiant Crusade",
        "notable",
        &[
            "+1000 to maximum Life",
            "20% of Damage from Hits is taken from your Sentinel of Radiance's Life before you",
        ],
    );
    let skill = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Sentinel of Radiance\" \
        skillId=\"SummonSentinelOfRadiance\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    // Override Sentinel life to 40 so a 100-damage hit redirects 20 per hit and exhausts it in 2
    // hits.
    let small_cfg = "<Input name=\"TotalRadianceSentinelLife\" number=\"40\"/>\
        <Input name=\"enemyPhysicalDamage\" number=\"100\"/>\
        <Input name=\"enemyCritChance\" number=\"0\"/>";
    let large_cfg = "<Input name=\"TotalRadianceSentinelLife\" number=\"50000\"/>\
        <Input name=\"enemyPhysicalDamage\" number=\"100\"/>\
        <Input name=\"enemyCritChance\" number=\"0\"/>";
    let nodes = [START_NODE, radiant];
    let small = run_ally(90, &nodes, "2", skill, "<ItemSet id=\"1\"/>", small_cfg)?;
    let large = run_ally(90, &nodes, "2", skill, "<ItemSet id=\"1\"/>", large_cfg)?;
    let life = small.stat("LifeRecoverable");
    let hit = small.stat("PhysicalTakenHit");
    // Small pool (40 life at 20% redirect) only adds +40 to TotalHitPool (not life / 0.8).
    assert!((small.stat("PhysicalTotalHitPool") - (life + 40.0)).abs() < 1e-6);
    assert!((large.stat("PhysicalTotalHitPool") - (life / 0.8)).abs() < 1e-6);
    assert!(small.stat("NumberOfDamagingHits") < large.stat("NumberOfDamagingHits"));
    assert!((small.stat("NumberOfDamagingHits") - (life + 40.0) / hit).abs() < 0.05);
    Ok(())
}
