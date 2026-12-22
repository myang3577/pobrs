//! Ally minion life pools (`TotalMinionLife`, `TotalRadianceSentinelLife`) and finite ally
//! damage redirection in hit-pool, maximum-hit, and EHP calculations.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, calculate_build};
use serde_json::json;

use crate::calc::fixtures::START_NODE;
use crate::{Node, TestResult, constants, data, item, tree};

fn ally_constants() -> Result<Poe1Constants, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let mut ally_table = vec![100.0; 100];
    ally_table[71] = 1644.0;
    ally_table[84] = 3236.0;
    consts.monster_tables.ally_life = ally_table.try_into()?;
    consts.skill_stat_map.insert("minion_maximum_life_+%".to_owned(), serde_json::from_value(json!({
        "mods": [{"name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": {"mod": {"name": "Life", "mod_type": "INC", "value": null,
                                                "flags": 0, "keyword_flags": 0, "tags": []}}}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?);
    consts.skill_stat_map.insert("active_skill_minion_life_+%_final".to_owned(), serde_json::from_value(json!({
        "mods": [{"name": "MinionModifier", "mod_type": "LIST", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": {"mod": {"name": "Life", "mod_type": "MORE", "value": null,
                                                "flags": 0, "keyword_flags": 0, "tags": []}}}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?);
    consts.skill_stat_map.insert("number_of_void_spawns_allowed".to_owned(), serde_json::from_value(json!({
        "mods": [{"name": "ActiveVoidSpawnLimit", "mod_type": "BASE", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": null}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?);
    consts.skill_stat_map.insert("base_number_of_golems_allowed".to_owned(), serde_json::from_value(json!({
        "mods": [{"name": "ActiveGolemLimit", "mod_type": "BASE", "flags": 0, "keyword_flags": 0,
                  "tags": [], "value": null}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?);
    consts.skill_stat_map.insert("minion_actor_level_is_user_level_up_to_maximum".to_owned(), serde_json::from_value(json!({
        "mods": [{"name": "SkillData", "mod_type": "LIST", "flags": 0, "keyword_flags": 0, "tags": [],
                  "value": {"key": "minionLevelIsPlayerLevel", "value": true}}],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    }))?);
    Ok(consts)
}

fn minion_skill(
    id: &str,
    name: &str,
    minion: &str,
    skill_types: &[&str],
    level: u32,
    level_req: u32,
    stat_set: &serde_json::Value,
) -> serde_json::Value {
    pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": name, "is_support": false, "cast_time": 0.75,
        "skill_types": skill_types, "minion_list": [minion],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": level, "level_requirement": level_req, "cost": {}, "reservation": {}}],
        "stat_sets": [stat_set]
    }))
}

fn stone_golem_skill() -> serde_json::Value {
    minion_skill(
        "SummonStoneGolemSafeguarding",
        "Summon Stone Golem of Safeguarding",
        "SummonedStoneGolem",
        &["CreatesMinion", "Golem", "Minion", "Spell"],
        20,
        72,
        &json!({
            "base_flags": [],
            "stat_keys": [],
            "constant_stats": [
                {"key": "base_number_of_golems_allowed", "value": 1.0},
                {"key": "stone_golem_melee_redirect", "value": 20.0}
            ],
            "stat_map": {
                "stone_golem_melee_redirect": {
                    "mods": [{
                        "name": "takenFromStoneGolemBeforeYou", "mod_type": "BASE", "value": null,
                        "flags": 0, "keyword_flags": 0,
                        "tags": [{"type": "GlobalEffect", "effectType": "Buff", "unscalable": true}]
                    }],
                    "groups": [], "div": null, "mult": null, "value": null,
                    "base": null, "skill_flag": null
                }
            },
            "levels": [{"level": 20, "stat_interpolation": [], "values": []}]
        }),
    )
}

fn push_ally_skills(skills: &mut Vec<serde_json::Value>) {
    let base_types = ["CreatesMinion", "Minion", "Spell"];
    skills.push(minion_skill(
        "AnimateGuardian",
        "Animate Guardian",
        "AnimatedArmour",
        &base_types,
        1,
        72,
        &json!({
            "base_flags": [], "stat_map": {},
            "stat_keys": ["active_skill_minion_life_+%_final"],
            "constant_stats": [],
            "levels": [{"level": 1, "stat_interpolation": [1], "values": [40.0]}]
        }),
    ));
    if let Some(guardian) = skills.last_mut() {
        guardian["minion_uses"] = json!(["Body Armour"]);
        guardian["minion_item_source"] = json!("item_set");
    }
    skills.push(pob_fixtures::complete_skill(json!({
        "alt_quality_stats": [],
        "id": "SupportCompanionship", "name": "Companionship", "is_support": true,
        "skill_types": [], "require_skill_types": ["CreatesMinion"],
        "add_skill_types": [], "exclude_skill_types": ["MinionsAreUndamagable"],
        "quality_stats": [{"stat_set_indexes": [], "stat": "minion_maximum_life_+%", "per_quality": 1.0}],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 72, "cost": {}, "reservation": {}}],
        "stat_sets": [{
            "base_flags": [],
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
    })));
    skills.push(minion_skill(
        "SummonSentinelOfRadiance",
        "Summon Sentinel of Radiance",
        "GuardianSentinel",
        &["CreatesMinion", "CreatesSentinelMinion", "Minion", "Spell"],
        20,
        12,
        &json!({
            "base_flags": [], "stat_map": {},
            "stat_keys": [],
            "constant_stats": [{"key": "minion_actor_level_is_user_level_up_to_maximum", "value": 85.0}],
            "levels": [{"level": 20, "stat_interpolation": [], "values": []}]
        }),
    ));
    skills.push(minion_skill(
        "SummonVoidSpawn",
        "Summon Void Spawn",
        "VoidSpawn",
        &base_types,
        20,
        72,
        &json!({
            "base_flags": [], "stat_map": {},
            "stat_keys": [],
            "constant_stats": [{"key": "number_of_void_spawns_allowed", "value": 3.0}],
            "levels": [{"level": 20, "stat_interpolation": [], "values": []}]
        }),
    ));
    skills.push(stone_golem_skill());
}

fn ally_data() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut val = serde_json::to_value(data()?)?;
    val["minions"] = json!({
        "AnimatedArmour": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [], "skill_list": ["TestStrike"],
            "name": "Animated Guardian", "life": 5.0, "damage": 0.0, "attack_time": 1.0,
            "mod_list": []
        },
        "GuardianSentinel": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [], "skill_list": ["TestStrike"],
            "name": "Sentinel of Radiance", "life": 12.0, "damage": 20.0, "attack_time": 0.83,
            "mod_list": []
        },
        "VoidSpawn": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [], "skill_list": ["TestStrike"],
            "limit": "ActiveVoidSpawnLimit", "name": "Void Spawn", "life": 3.0, "damage": 10.0, "attack_time": 1.0,
            "mod_list": []
        },
        "SummonedStoneGolem": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [], "skill_list": ["TestStrike"],
            "limit": "ActiveGolemLimit", "name": "Stone Golem", "life": 4.0, "damage": 10.0, "attack_time": 1.0,
            "mod_list": []
        }
    });
    let skills = val["skills"].as_array_mut().ok_or("skills array")?;
    push_ally_skills(skills);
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
    Ok(calculate_build(
        &BuildDocument::parse(&xml)?,
        &tree(nodes)?,
        &ally_data()?,
        &ally_constants()?,
        crate::parser(),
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
        <Input name=\"enemyIsBoss\" string=\"None\"/>\
        <Input name=\"enemyPhysicalDamage\" number=\"100\"/>\
        <Input name=\"enemyCritChance\" number=\"0\"/>";
    let large_cfg = "<Input name=\"TotalRadianceSentinelLife\" number=\"50000\"/>\
        <Input name=\"enemyIsBoss\" string=\"None\"/>\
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

#[test]
fn void_spawn_publishes_limit_stat_for_redirect_and_override() -> TestResult {
    let void_node = Node(
        2,
        "Void Shelter",
        "notable",
        &[
            "4% of Damage from Hits is taken from Void Spawns' Life before you per Void Spawn",
            "10% increased maximum Life per Summoned Void Spawn",
        ],
    );
    let skill = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Void Spawn\" \
        skillId=\"SummonVoidSpawn\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let nodes = [START_NODE, void_node];
    let computed = run_ally(90, &nodes, "2", skill, "<ItemSet id=\"1\"/>", "")?;
    assert_eq!(computed.stat("ActiveVoidSpawnLimit"), 3.0);
    // 4% per Void Spawn * 3 = 12%; 1644 * 3 life each * 3 spawns = 14796.
    assert_eq!(computed.stat("VoidSpawnAllyDamageMitigation"), 12.0);
    assert_eq!(computed.stat("TotalVoidSpawnLife"), 14_796.0);
    let base_only = run_ally(90, &[START_NODE], "", skill, "<ItemSet id=\"1\"/>", "")?;
    assert!(computed.stat("Life") > base_only.stat("Life"));

    let overridden = run_ally(
        90,
        &nodes,
        "2",
        skill,
        "<ItemSet id=\"1\"/>",
        "<Input name=\"TotalVoidSpawnLife\" number=\"50\"/>",
    )?;
    assert_eq!(overridden.stat("TotalVoidSpawnLife"), 50.0);
    assert!(
        (overridden.stat("PhysicalTotalHitPool") - (overridden.stat("LifeRecoverable") + 50.0))
            .abs()
            < 1e-6
    );
    Ok(())
}

#[test]
fn summoned_minion_config_overrides_computed_count_instead_of_adding() -> TestResult {
    let per_minion = Node(
        2,
        "Minion Mastery",
        "notable",
        &["+100 to Armour per Minion"],
    );
    let two_skills = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Animate Guardian\" \
        skillId=\"AnimateGuardian\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>\
        <Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Sentinel of Radiance\" \
        skillId=\"SummonSentinelOfRadiance\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let nodes = [START_NODE, per_minion];
    let auto = run_ally(90, &nodes, "2", two_skills, "<ItemSet id=\"1\"/>", "")?;
    assert_eq!(auto.stat("Armour"), 200.0);

    // Config count 3 overrides the 2 active minions (300 Armor, not 500).
    let overridden = run_ally(
        90,
        &nodes,
        "2",
        two_skills,
        "<ItemSet id=\"1\"/>",
        "<Input name=\"multiplierSummonedMinion\" number=\"3\"/>",
    )?;
    assert_eq!(overridden.stat("Armour"), 300.0);

    // Zero leaves the computed count intact.
    let zero_cfg = run_ally(
        90,
        &nodes,
        "2",
        two_skills,
        "<ItemSet id=\"1\"/>",
        "<Input name=\"multiplierSummonedMinion\" number=\"0\"/>",
    )?;
    assert_eq!(zero_cfg.stat("Armour"), 200.0);
    Ok(())
}

#[test]
fn stone_golem_of_safeguarding_redirects_only_melee_hits() -> TestResult {
    let skill = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Stone Golem of Safeguarding\" \
        skillId=\"SummonStoneGolemSafeguarding\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let run_kind = |kind: &str| {
        run_ally(
            90,
            &[START_NODE],
            "",
            skill,
            "<ItemSet id=\"1\"/>",
            &format!("<Input name=\"enemyDamageType\" string=\"{kind}\"/>"),
        )
    };
    let melee = run_kind("Melee")?;
    assert_eq!(melee.stat("StoneGolemAllyDamageMitigation"), 20.0);
    assert_eq!(melee.stat("TotalStoneGolemLife"), 6_576.0);
    assert!(
        (melee.stat("PhysicalTotalHitPool") - melee.stat("LifeRecoverable") / 0.8).abs() < 1e-6
    );

    let average = run_kind("Average")?;
    assert_eq!(average.stat("StoneGolemAllyDamageMitigation"), 5.0);

    let spell = run_kind("Spell")?;
    assert_eq!(spell.stat("StoneGolemAllyDamageMitigation"), 0.0);
    assert_eq!(spell.stat("TotalStoneGolemLife"), 0.0);
    Ok(())
}

#[test]
fn companionship_merges_shared_pool_with_skill_redirect() -> TestResult {
    let radiant = Node(
        2,
        "Radiant Crusade",
        "notable",
        &["20% of Damage from Hits is taken from your Sentinel of Radiance's Life before you"],
    );
    let skill = "<Skill enabled=\"true\" slot=\"\">\
        <Gem nameSpec=\"Summon Sentinel of Radiance\" skillId=\"SummonSentinelOfRadiance\" \
        level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
        <Gem nameSpec=\"Companionship\" skillId=\"SupportCompanionship\" \
        level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let out = run_ally(
        98,
        &[START_NODE, radiant],
        "2",
        skill,
        "<ItemSet id=\"1\"/>",
        "",
    )?;
    // Companionship (15%) and Radiant Crusade (20%) share one Sentinel life pool (35% total).
    assert_eq!(out.stat("MinionAllyDamageMitigation"), 35.0);
    assert_eq!(out.stat("TotalMinionLife"), 38_832.0);
    assert_eq!(out.stat("RadianceSentinelAllyDamageMitigation"), 0.0);
    assert_eq!(out.stat("TotalRadianceSentinelLife"), 0.0);
    assert!((out.stat("PhysicalTotalHitPool") - out.stat("LifeRecoverable") / 0.65).abs() < 1e-6);
    Ok(())
}

#[test]
fn bone_barrier_per_minion_pdr_scales_and_caps_at_limit() -> TestResult {
    let bone_barrier = Node(
        2,
        "Bone Barrier",
        "notable",
        &["1% additional Physical Damage Reduction per Minion, up to 10%"],
    );
    let void_skill = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Void Spawn\" \
        skillId=\"SummonVoidSpawn\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let nodes = [START_NODE, bone_barrier];
    let three = run_ally(90, &nodes, "2", void_skill, "<ItemSet id=\"1\"/>", "")?;
    assert_eq!(three.stat("BasePhysicalDamageReduction"), 3.0);

    let capped = run_ally(
        90,
        &nodes,
        "2",
        void_skill,
        "<ItemSet id=\"1\"/>",
        "<Input name=\"multiplierSummonedMinion\" number=\"15\"/>",
    )?;
    assert_eq!(capped.stat("BasePhysicalDamageReduction"), 10.0);
    Ok(())
}
