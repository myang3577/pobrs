//! Integration tests for `damage_incremental_effectiveness`, `stat_set_indexes`,
//! `base_flags`, attack `HitChance` / `CritMultiplier`, damaging ailments, and `FullDPS`.

use serde_json::{Value, json};

fn stat_entry(name: &str, mod_type: &str, key: Option<&str>, flags: u64) -> Value {
    let val = key.map_or(Value::Null, |k| json!({ "key": k }));
    json!({
        "mods": [{ "name": name, "mod_type": mod_type, "value": val, "flags": flags, "keyword_flags": 0, "tags": [] }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    })
}

fn test_constants() -> Result<pob_data_gen::constants::Poe2Constants, String> {
    let bundle = json!({
        "game_constants": { "SkillDamageBaseEffectiveness": 1.0 },
        "monster_tables": { "monsterAilmentThresholdTable": [100.0, 100.0] },
        "skill_stat_map": {
            "spell_minimum_base_fire_damage": stat_entry("SkillData", "LIST", Some("FireMin"), 0),
            "spell_maximum_base_fire_damage": stat_entry("SkillData", "LIST", Some("FireMax"), 0),
            "spell_minimum_base_physical_damage": stat_entry("SkillData", "LIST", Some("PhysicalMin"), 0),
            "spell_maximum_base_physical_damage": stat_entry("SkillData", "LIST", Some("PhysicalMax"), 0),
            "test_bleed_chance": stat_entry("BleedChance", "BASE", None, 0),
            "test_poison_chance": stat_entry("PoisonChance", "BASE", None, 0),
            "test_area_damage": stat_entry("Damage", "MORE", None, 512)
        }
    });
    pob_fixtures::poe2_constants_with(bundle).map_err(|e| e.to_string())
}

fn run_case(
    level: u32,
    bases: &Value,
    skills: &Value,
    items: &str,
    skill_block: &str,
    config_block: &str,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let tree: pob_data_gen::tree::PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "nodes": [{
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false,
            "id": 1, "name": "Start", "kind": "normal", "stats": [],
            "in_edges": [], "out_edges": [], "grant_passive_points": 0,
            "orbit_index": null, "orbit": null, "group_id": null,
            "class_start_index": null, "ascendancy_name": null
        }],
        "groups": [],
        "classes": [{
            "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
            "base_str": 7, "base_dex": 7, "base_int": 15
        }],
        "upstream_commit": "test", "tree_version": "0_5", "game": "poe2"
    }))
    .map_err(|e| e.to_string())?;
    let data: pob_data_gen::game_data::GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": "poe2", "upstream_commit": "test", "gems": [], "bases": bases, "skills": skills
        })))
        .map_err(|e| e.to_string())?;
    let xml = format!(
        r#"<PathOfBuilding2>
  <Build level="{level}" className="Sorceress" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
  {items}
  <Skills>{skill_block}</Skills>
  <Config activeConfigSet="1"><ConfigSet id="1">{config_block}</ConfigSet></Config>
</PathOfBuilding2>"#
    );
    let doc = pob_core::build_xml::BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    let constants = test_constants()?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree, &constants);
    Ok(
        pob_poe2::calc::calculate_build(&doc, &tree, &data, &constants, &parser)
            .map_err(|e| e.to_string())?
            .output,
    )
}

fn make_skill(
    id: &str,
    cast_time: Option<f64>,
    skill_types: &[&str],
    level_req: u32,
    stat_sets: &Value,
) -> Value {
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": false, "cast_time": cast_time,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": skill_types, "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": level_req, "cost": {}, "reservation": {} }],
        "stat_sets": stat_sets
    })
}

#[test]
fn damage_incremental_effectiveness_scales_effectiveness_exponentially() -> Result<(), String> {
    let skills = json!([make_skill(
        "ScaleSpellPlayer",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        11,
        &json!([{
            "stat_map": {},
            "label": null,
            "base_effectiveness": 1.0,
            "incremental_effectiveness": 0.1,
            "damage_incremental_effectiveness": 0.05,
            "base_flags": ["spell", "hit"],
            "stat_keys": ["spell_minimum_base_fire_damage", "spell_maximum_base_fire_damage"],
            "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 11.0, "stat_interpolation": [3, 3], "values": [10.0, 10.0] }]
        }]),
    )]);
    let out = run_case(
        11,
        &json!([]),
        &skills,
        "",
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="S" skillId="ScaleSpellPlayer" level="1" enabled="true"/></Skill>"#,
        "",
    )?;
    // (1 + 0.1 * 10) * (1.05)^10 * 10 = 2.0 * 1.6288946 * 10 -> 33.
    assert_eq!(out.number("FireMinBase"), Some(33.0));
    Ok(())
}

#[test]
fn gem_stat_set_index_and_base_flags_select_stat_set_and_flags() -> Result<(), String> {
    let skills = json!([make_skill(
        "MultiSetSpellPlayer",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        1,
        &json!([
            {
                "stat_map": {},
                "label": "First", "base_flags": ["spell", "hit"], "stat_keys": [],
                "constant_stats": [
                    { "key": "spell_minimum_base_fire_damage", "value": 50.0 },
                    { "key": "spell_maximum_base_fire_damage", "value": 50.0 }
                ],
                "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
            },
            {
                "stat_map": {},
                "label": "Second", "base_flags": ["spell", "area", "hit"], "stat_keys": [],
                "constant_stats": [
                    { "key": "spell_minimum_base_fire_damage", "value": 100.0 },
                    { "key": "spell_maximum_base_fire_damage", "value": 100.0 },
                    { "key": "test_area_damage", "value": 50.0 }
                ],
                "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
            }
        ]),
    )]);
    let gem = r#"<Skill mainActiveSkill="1" enabled="true">
      <Gem nameSpec="M" skillId="MultiSetSpellPlayer" level="1" enabled="true">
        <StatSetIndex grantedEffect="MultiSetSpellPlayer" index="2"/>
      </Gem>
    </Skill>"#;
    let out = run_case(
        1,
        &json!([]),
        &skills,
        "",
        gem,
        r#"<Input name="enemyFireResist" number="0"/><Input name="enemyArmour" number="0"/>"#,
    )?;
    // Stat set 2 has base 100 fire and 50% MORE Area Damage from base_flags.
    assert_eq!(out.number("FireMinBase"), Some(100.0));
    let hit = out.number("AverageHit").ok_or("no AverageHit")?;
    assert!((hit - 150.0).abs() < 1e-9, "hit={hit}");
    Ok(())
}

#[test]
fn attack_hit_chance_and_crit_multiplier_use_enemy_evasion_and_local_accuracy() -> Result<(), String>
{
    let bases = json!([{
        "implicit_mod_types": [],
        "name": "Test Sword", "item_type": "One Hand Sword", "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "weapon": {
            "phys_min": 50, "phys_max": 50, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 5.0,
            "attack_rate_base": 1.5, "range": 11
        }
    }]);
    let skills = json!([make_skill(
        "StrikePlayer",
        None,
        &["Attack", "Melee"],
        1,
        &json!([{
            "stat_map": {},
            "label": null, "base_flags": ["attack", "melee", "hit"],
            "stat_keys": [], "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]),
    )]);
    let items = r#"<Items activeItemSet="1">
      <Item id="1">
Rarity: Rare
Test Blade
Test Sword
+200 to Accuracy Rating
+35% to Critical Damage Bonus
      </Item>
      <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>
    </Items>"#;
    let out = run_case(
        1,
        &bases,
        &skills,
        items,
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="St" skillId="StrikePlayer" level="1" enabled="true"/></Skill>"#,
        r#"<Input name="enemyEvasion" number="1000"/><Input name="enemyArmour" number="0"/>"#,
    )?;
    let hit_chance = out.number("HitChance").ok_or("no HitChance")?;
    assert!(
        hit_chance > 5.0 && hit_chance < 100.0,
        "hit_chance={hit_chance}"
    );
    let crit_mult = out.number("CritMultiplier").ok_or("no CritMultiplier")?;
    assert!((crit_mult - 2.35).abs() < 1e-9, "crit_mult={crit_mult}");
    Ok(())
}

#[test]
fn ailments_ignite_bleed_poison_combined_and_full_dps() -> Result<(), String> {
    let skills = json!([make_skill(
        "AilmentSpellPlayer",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        1,
        &json!([{
            "stat_map": {},
            "label": null, "base_flags": ["spell", "hit"], "stat_keys": [],
            "constant_stats": [
                { "key": "spell_minimum_base_fire_damage", "value": 100.0 },
                { "key": "spell_maximum_base_fire_damage", "value": 100.0 },
                { "key": "spell_minimum_base_physical_damage", "value": 100.0 },
                { "key": "spell_maximum_base_physical_damage", "value": 100.0 },
                { "key": "test_bleed_chance", "value": 100.0 },
                { "key": "test_poison_chance", "value": 100.0 }
            ],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]),
    )]);
    let out = run_case(
        1,
        &json!([]),
        &skills,
        "",
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="A" skillId="AilmentSpellPlayer" level="1" enabled="true"/></Skill>"#,
        r#"<Input name="enemyFireResist" number="0"/><Input name="enemyChaosResist" number="0"/><Input name="enemyArmour" number="0"/>"#,
    )?;
    // Ignite: 20% Flammability per hit, and 8 hits in 8s -> 100% chance -> 1 stack -> 20 DPS.
    // Bleed: 100 * 0.15 = 15 DPS; Poison: 100 * 0.2 = 20 DPS.
    let ignite = out.number("IgniteDPS").ok_or("no IgniteDPS")?;
    let bleed = out.number("BleedDPS").ok_or("no BleedDPS")?;
    let poison = out.number("PoisonDPS").ok_or("no PoisonDPS")?;
    let total_dps = out.number("TotalDPS").ok_or("no TotalDPS")?;
    let combined = out.number("CombinedDPS").ok_or("no CombinedDPS")?;
    let full = out.number("FullDPS").ok_or("no FullDPS")?;
    assert!((ignite - 20.0).abs() < 1e-6, "ignite={ignite}");
    assert!((bleed - 15.0).abs() < 1e-6, "bleed={bleed}");
    assert!((poison - 20.0).abs() < 1e-6, "poison={poison}");
    assert!((combined - (total_dps + ignite + bleed + poison)).abs() < 1e-6);
    assert!(
        (full - combined).abs() < 1e-6,
        "full={full} combined={combined}"
    );
    Ok(())
}

#[test]
fn parity_enemy_crit_excess_hit_bifurcate_and_default_bow() -> Result<(), String> {
    let bases = json!([{
        "implicit_mod_types": [],
        "name": "Test Bow", "item_type": "Bow", "tags": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
        "weapon": {
            "phys_min": 100, "phys_max": 100, "fire_min": 0, "fire_max": 0,
            "cold_min": 0, "cold_max": 0, "lightning_min": 0, "lightning_max": 0,
            "chaos_min": 0, "chaos_max": 0, "crit_chance_base": 10.0,
            "attack_rate_base": 1.5, "range": 11
        }
    }]);
    let skills = json!([{
        "quality_stats": [], "alt_quality_stats": [],
        "id": "MeleeBowPlayer", "name": "Bow Shot", "is_support": false, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Attack", "Projectile", "Bow"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [
            { "stat_interpolation": [], "level": 1, "level_requirement": 0, "cost": {}, "reservation": {}, "base_multiplier": null },
            { "stat_interpolation": [], "level": 10, "level_requirement": 36, "cost": {}, "reservation": {}, "base_multiplier": 2.0 }
        ],
        "stat_sets": [{
            "stat_map": {},
            "label": null, "base_flags": ["attack", "projectile"], "stat_keys": [], "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    }]);
    let items = r#"<Items activeItemSet="1">
      <Item id="1">
Rarity: Rare
Test Quiver
Test Bow
+5000 to Accuracy Rating
      </Item>
      <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>
    </Items>"#;
    let cfg = r#"<Input name="enemyEvasion" number="1000"/><Input name="enemyArmour" number="0"/><Input name="enemyDamageType" string="Untyped"/>
      <Input name="customMods" string="Chance to Hit with Attacks can exceed 100%&#10;Gain additional Critical Hit Chance equal to 25% of excess chance to Hit with Attacks&#10;Your Critical Damage Bonus is 250%&#10;Bifurcates Critical Hits&#10;Hits have 25% reduced Critical Hit Chance against you&#10;Enemy Critical Hit Chance against you is Unlucky&#10;Hits against you have 40% reduced Critical Damage Bonus"/>"#;
    // The bow grants its default attack in a group of the skill set (`CalcSetup.lua:707-716`).
    let out = run_case(40, &bases, &skills, items, r#"<SkillSet id="1"/>"#, cfg)?;
    let uncapped = out
        .number("AccuracyHitChanceUncapped")
        .ok_or("missing AccuracyHitChanceUncapped")?;
    assert!(uncapped > 100.0, "uncapped={uncapped}");
    let crit_mult = out
        .number("CritMultiplier")
        .ok_or("missing CritMultiplier")?;
    assert!(crit_mult > 3.5, "crit_mult={crit_mult}");
    let enemy_crit = out
        .number("EnemyCritChance")
        .ok_or("missing EnemyCritChance")?;
    assert!(
        (enemy_crit - 0.140_625).abs() < 1e-6,
        "enemy_crit={enemy_crit}"
    );
    assert_eq!(out.number("CritExtraDamageReduction"), Some(0.0));
    // Default enemy crit chance 5% * 30% base bonus * (1 - 40% INC crit damage bonus) = 1.009
    let crit_effect = out
        .number("EnemyCritEffect")
        .ok_or("missing EnemyCritEffect")?;
    assert!(
        crit_effect > 1.0 && crit_effect < 1.015,
        "crit_effect={crit_effect}"
    );
    assert_eq!(out.number("MainHand.PhysicalMinBase"), Some(200.0));
    Ok(())
}
