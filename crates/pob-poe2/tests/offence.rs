//! Skill gems, support gems, damage conversion, and enemy mitigation on synthetic data.

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe2::calc::{CalcOutput, calculate_build_with_constants};
use serde_json::{Value, json};

/// Maps a stat to modifier templates that the scaled stat value fills.
fn mapping(name: &str, mod_type: &str, value: &Value) -> Value {
    json!({
        "mods": [{
            "name": name, "mod_type": mod_type, "value": value, "flags": 0,
            "keyword_flags": 0, "tags": []
        }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null,
        "skill_flag": null
    })
}

fn constants() -> Result<GameConstantsBundle, String> {
    let data = |key: &str| json!({ "key": key });
    let bundle = json!({
        "game": "poe2", "upstream_commit": "test",
        "character_constants": {}, "monster_constants": {},
        "game_constants": { "SkillDamageBaseEffectiveness": 2.0 },
        "monster_tables": {},
        "skill_stat_map": {
            "spell_minimum_base_fire_damage": mapping("SkillData", "LIST", &data("FireMin")),
            "spell_maximum_base_fire_damage": mapping("SkillData", "LIST", &data("FireMax")),
            "spell_minimum_base_physical_damage": mapping("SkillData", "LIST", &data("PhysicalMin")),
            "spell_maximum_base_physical_damage": mapping("SkillData", "LIST", &data("PhysicalMax")),
            "test_more_damage": mapping("Damage", "MORE", &Value::Null),
            "test_convert_to_fire": mapping("SkillPhysicalDamageConvertToFire", "BASE", &Value::Null),
            "test_gain_as_cold": mapping("DamageGainAsCold", "BASE", &Value::Null),
            "test_fire_pen": mapping("FirePenetration", "BASE", &Value::Null),
            "test_life_per_spirit": mapping("LifeReservePercentPerSpirit", "BASE", &Value::Null)
        }
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

fn tree() -> Result<PassiveTreeData, String> {
    let class = json!({
        "start_node": 1, "ascendancies": [], "name": "Sorceress", "id": 7,
        "base_int": 15, "base_dex": 7, "base_str": 7
    });
    let start = json!({
        "mastery_effect_ids": [],
        "stats": [], "in_edges": [], "out_edges": [], "grant_passive_points": 0,
        "orbit_index": null, "orbit": null, "group_id": null, "class_start_index": null,
        "ascendancy_name": null, "kind": "normal", "name": "Start", "id": 1
    });
    let bundle = json!({
        "mastery_effects": {},
        "nodes": [start], "groups": [], "classes": [class],
        "upstream_commit": "test", "tree_version": "0_5", "game": "poe2"
    });
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

/// Stat of the test spell: stat id, interpolation type, and value at level 1.
type SpellStat = (&'static str, u8, f64);

/// A spell with stats at level 1, and the support that the build links to it.
fn game_data(spell_stats: &[SpellStat], support: &Value) -> Result<GameDataBundle, String> {
    let keys: Vec<&str> = spell_stats.iter().map(|s| s.0).collect();
    let kinds: Vec<u8> = spell_stats.iter().map(|s| s.1).collect();
    let values: Vec<f64> = spell_stats.iter().map(|s| s.2).collect();
    let spell = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "TestBoltPlayer", "name": "Test Bolt", "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": ["Spell", "Damage", "Fire", "HasReservation"],
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{
            "stat_interpolation": [],
            "level": 1, "level_requirement": 1, "cost": {},
            "reservation": { "spiritReservationFlat": 30 }
        }],
        "stat_sets": [{
            "base_flags": [], "stat_map": {},
            "label": null, "base_effectiveness": 1.0, "incremental_effectiveness": 0.0,
            "stat_keys": keys, "constant_stats": [],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": kinds, "values": values }]
        }]
    });
    let bundle = pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test", "bases": [], "gems": [],
        "skills": [spell, support]
    }));
    serde_json::from_value(bundle).map_err(|e| e.to_string())
}

/// A support gem with constant stats. It needs the skill types in `require`.
fn support(require: &[&str], stats: &[(&str, f64)]) -> Value {
    let constant: Vec<Value> = stats
        .iter()
        .map(|(key, value)| json!({ "key": key, "value": value }))
        .collect();
    json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "TestSupportPlayer", "name": "Test Support", "is_support": true,
        "cast_time": null, "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": [], "require_skill_types": require,
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 0, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "base_flags": [], "stat_map": {},
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [], "constant_stats": constant,
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    })
}

fn run_gems(
    gems_xml: &str,
    config: &str,
    data: &GameDataBundle,
    constants: &GameConstantsBundle,
) -> Result<CalcOutput, String> {
    let xml = format!(
        r#"<PathOfBuilding2>
  <Build level="1" className="Sorceress" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="7" nodes=""/></Tree>
  <Skills><Skill mainActiveSkill="1" enabled="true">{gems_xml}</Skill></Skills>
  <Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config>
</PathOfBuilding2>"#
    );
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build_with_constants(&doc, &tree()?, data, constants).output)
}

/// Runs the build with the spell and the support in socket group 1, and the config inputs.
fn run(spell_stats: &[SpellStat], support_def: &Value, config: &str) -> Result<CalcOutput, String> {
    let gems = r#"<Gem nameSpec="Test Bolt" skillId="TestBoltPlayer" level="1" enabled="true"/>
    <Gem nameSpec="Test Support" skillId="TestSupportPlayer" level="1" enabled="true"/>"#;
    let data = game_data(spell_stats, support_def)?;
    run_gems(gems, config, &data, &constants()?)
}

/// Config that gives the enemy no resistance and no armour.
const BARE_ENEMY: &str = r#"<Input name="enemyFireResist" number="0"/>
<Input name="enemyColdResist" number="0"/><Input name="enemyArmour" number="0"/>"#;

const FIRE: [SpellStat; 2] = [
    ("spell_minimum_base_fire_damage", 1, 100.0),
    ("spell_maximum_base_fire_damage", 1, 200.0),
];

fn average_hit(out: &CalcOutput) -> Result<f64, String> {
    out.number("AverageHit")
        .ok_or_else(|| "no AverageHit".to_owned())
}

#[test]
fn static_stats_and_support_more_multiplier() -> Result<(), String> {
    let plain = support(&["Spell"], &[]);
    assert!((average_hit(&run(&FIRE, &plain, BARE_ENEMY)?)? - 150.0).abs() < 1e-9);
    let more = support(&["Spell"], &[("test_more_damage", 50.0)]);
    let out = run(&FIRE, &more, BARE_ENEMY)?;
    assert!((average_hit(&out)? - 225.0).abs() < 1e-9);
    assert_eq!(out.number("FireMinBase"), Some(100.0));
    Ok(())
}

#[test]
fn effectiveness_interpolation_uses_the_game_constant() -> Result<(), String> {
    let stats = [
        ("spell_minimum_base_fire_damage", 3, 50.0),
        ("spell_maximum_base_fire_damage", 3, 50.0),
    ];
    let plain = support(&["Spell"], &[]);
    let out = run(&stats, &plain, BARE_ENEMY)?;
    // 2.0 (game constant) * 1.0 (effectiveness) * 50.
    assert_eq!(out.number("FireMinBase"), Some(100.0));
    Ok(())
}

#[test]
fn support_that_does_not_fit_the_skill_is_not_linked() -> Result<(), String> {
    let attack_only = support(&["Attack"], &[("test_more_damage", 50.0)]);
    let out = run(&FIRE, &attack_only, BARE_ENEMY)?;
    assert!((average_hit(&out)? - 150.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn conversion_and_gain_as_extra() -> Result<(), String> {
    let stats = [
        ("spell_minimum_base_physical_damage", 1, 100.0),
        ("spell_maximum_base_physical_damage", 1, 100.0),
    ];
    let converting = support(&["Spell"], &[("test_convert_to_fire", 50.0)]);
    let out = run(&stats, &converting, BARE_ENEMY)?;
    assert_eq!(out.number("PhysicalSummedMinBase"), Some(50.0));
    assert_eq!(out.number("FireSummedMinBase"), Some(50.0));
    assert!((average_hit(&out)? - 100.0).abs() < 1e-9);
    let both = support(
        &["Spell"],
        &[("test_convert_to_fire", 50.0), ("test_gain_as_cold", 20.0)],
    );
    let out = run(&stats, &both, BARE_ENEMY)?;
    assert_eq!(out.number("ColdSummedMinBase"), Some(20.0));
    assert!((average_hit(&out)? - 120.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn enemy_resistance_and_penetration() -> Result<(), String> {
    let config = r#"<Input name="enemyFireResist" number="40"/>"#;
    let plain = support(&["Spell"], &[]);
    assert!((average_hit(&run(&FIRE, &plain, config)?)? - 90.0).abs() < 1e-9);
    let piercing = support(&["Spell"], &[("test_fire_pen", 10.0)]);
    assert!((average_hit(&run(&FIRE, &piercing, config)?)? - 105.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn skill_reserves_spirit() -> Result<(), String> {
    let out = run(&FIRE, &support(&["Spell"], &[]), BARE_ENEMY)?;
    let spirit = out.number("Spirit").ok_or("no Spirit")?;
    assert_eq!(out.number("SpiritReserved"), Some(30.0));
    assert_eq!(out.number("SpiritUnreserved"), Some(spirit - 30.0));
    Ok(())
}

#[test]
fn life_reserve_percent_per_spirit_moves_spirit_to_life() -> Result<(), String> {
    // 30 Spirit at 0.5% Life per Spirit reserves 15% of Life instead (`CalcDefence.lua:250`).
    let linked = support(&["Spell"], &[("test_life_per_spirit", 0.5)]);
    let out = run(&FIRE, &linked, BARE_ENEMY)?;
    let life = out.number("Life").ok_or("no Life")?;
    let reserved = (life * 15.0 / 100.0).ceil();
    assert_eq!(out.number("SpiritReserved"), Some(0.0));
    assert_eq!(out.group_spirit_reservations[0].flat, 0.0);
    assert_eq!(out.group_spirit_reservations[0].percent, 0.0);
    assert_eq!(out.number("LifeReserved"), Some(reserved));
    assert_eq!(out.number("LifeUnreserved"), Some(life - reserved));
    assert_eq!(out.number("ManaReserved"), Some(0.0));
    Ok(())
}

#[test]
fn reserving_most_life_sets_low_life_before_resistances() -> Result<(), String> {
    let low_life_mod =
        r#"<Input name="customMods" string="+20% to Fire Resistance while on Low Life"/>"#;
    let config = format!("{BARE_ENEMY}{low_life_mod}");
    // 30 Spirit at 2.5% Life per Spirit reserves 75% of Life: 25% unreserved is below 35%.
    let heavy = run(
        &FIRE,
        &support(&["Spell"], &[("test_life_per_spirit", 2.5)]),
        &config,
    )?;
    let light = run(
        &FIRE,
        &support(&["Spell"], &[("test_life_per_spirit", 0.5)]),
        &config,
    )?;
    let base = run(
        &FIRE,
        &support(&["Spell"], &[("test_life_per_spirit", 0.5)]),
        BARE_ENEMY,
    )?;
    assert_eq!(
        heavy.number("FireResist"),
        Some(base.number("FireResist").ok_or("no resist")? + 20.0)
    );
    assert_eq!(light.number("FireResist"), base.number("FireResist"));
    Ok(())
}

#[test]
fn support_implicit_or_require_and_postfix_exclude_expressions() -> Result<(), String> {
    // Implicit OR: ["Spell", "Attack"] matches Spell even though Attack (last entry) is absent.
    let implicit_or = support(&["Spell", "Attack"], &[("test_more_damage", 50.0)]);
    let out = run(&FIRE, &implicit_or, BARE_ENEMY)?;
    assert!((average_hit(&out)? - 225.0).abs() < 1e-9);

    // Postfix exclude: ["Fire", "Attack", "AND"] does not exclude a Fire Spell.
    let mut exclude_and_miss = support(&["Spell"], &[("test_more_damage", 50.0)]);
    exclude_and_miss["exclude_skill_types"] = json!(["Fire", "Attack", "AND"]);
    let out = run(&FIRE, &exclude_and_miss, BARE_ENEMY)?;
    assert!((average_hit(&out)? - 225.0).abs() < 1e-9);

    // Postfix exclude: ["Fire", "Spell", "AND"] excludes a Fire Spell.
    let mut exclude_and_hit = support(&["Spell"], &[("test_more_damage", 50.0)]);
    exclude_and_hit["exclude_skill_types"] = json!(["Fire", "Spell", "AND"]);
    let out = run(&FIRE, &exclude_and_hit, BARE_ENEMY)?;
    assert!((average_hit(&out)? - 150.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn spirit_reservation_caps_at_total_and_guards_zero_efficiency() -> Result<(), String> {
    // -100% SpiritReservationEfficiency must not produce Inf/NaN.
    let zero_eff =
        r#"<Input name="customMods" string="100% reduced Spirit Reservation Efficiency"/>"#;
    let out = run(&FIRE, &support(&["Spell"], &[]), zero_eff)?;
    assert_eq!(out.number("SpiritReserved"), Some(0.0));
    assert_eq!(out.number("SpiritUnreserved"), out.number("Spirit"));

    // Over-reservation caps SpiritReserved at total Spirit (100 from default quests).
    let bolt = r#"<Gem nameSpec="Test Bolt" skillId="TestBoltPlayer" level="1" enabled="true"/>"#;
    let out = run_gems(
        &bolt.repeat(4),
        "",
        &game_data(&FIRE, &support(&["Spell"], &[]))?,
        &constants()?,
    )?;
    assert_eq!(out.number("SpiritReserved"), Some(100.0));
    assert_eq!(out.number("SpiritReservedPercent"), Some(100.0));
    assert_eq!(out.number("SpiritUnreserved"), Some(-20.0));
    Ok(())
}

#[test]
fn ehp_reads_flat_physical_and_elemental_damage_reduction() -> Result<(), String> {
    let mut constants_val = serde_json::to_value(constants()?).map_err(|e| e.to_string())?;
    constants_val["skill_stat_map"]["test_flat_pdr"] = json!({
        "mods": [{ "name": "PhysicalDamageReduction", "mod_type": "BASE", "value": null, "flags": 0, "keyword_flags": 0, "tags": [{ "type": "GlobalEffect", "effectType": "Buff" }] }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    constants_val["skill_stat_map"]["test_flat_edr"] = json!({
        "mods": [{ "name": "ElementalDamageReduction", "mod_type": "BASE", "value": null, "flags": 0, "keyword_flags": 0, "tags": [{ "type": "GlobalEffect", "effectType": "Buff" }] }],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    });
    let constants: GameConstantsBundle =
        serde_json::from_value(constants_val).map_err(|e| e.to_string())?;
    let buff = json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": "TestDrBuffPlayer", "name": "Test DR Buff", "is_support": false, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": ["Buff", "Persistent"], "require_skill_types": [],
        "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{ "stat_interpolation": [], "level": 1, "level_requirement": 1, "cost": {}, "reservation": {} }],
        "stat_sets": [{
            "base_flags": [], "stat_map": {},
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [],
            "constant_stats": [
                { "key": "test_flat_pdr", "value": 10.0 },
                { "key": "test_flat_edr", "value": 15.0 }
            ],
            "levels": [{ "level": 1, "actor_level": 1.0, "stat_interpolation": [], "values": [] }]
        }]
    });
    let mut data_val = serde_json::to_value(game_data(&FIRE, &support(&["Spell"], &[]))?)
        .map_err(|e| e.to_string())?;
    data_val["skills"]
        .as_array_mut()
        .ok_or("missing skills array")?
        .push(buff);
    let data: GameDataBundle = serde_json::from_value(data_val).map_err(|e| e.to_string())?;
    let gem =
        r#"<Gem nameSpec="Test DR Buff" skillId="TestDrBuffPlayer" level="1" enabled="true"/>"#;
    let out = run_gems(
        gem,
        r#"<Input name="enemyArmour" number="0"/>"#,
        &data,
        &constants,
    )?;
    assert_eq!(out.number("PhysicalDamageReduction"), Some(10.0));
    assert_eq!(out.number("FireDamageReduction"), Some(15.0));
    assert_eq!(out.number("ColdDamageReduction"), Some(15.0));
    assert_eq!(out.number("LightningDamageReduction"), Some(15.0));
    assert_eq!(out.number("ChaosDamageReduction"), Some(0.0));
    Ok(())
}

#[test]
fn chill_stacks_and_chill_effect_damage_taken() -> Result<(), String> {
    let chilled = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
    let plain = run(
        &FIRE,
        &support(&["Spell"], &[]),
        &format!("{BARE_ENEMY}{chilled}"),
    )?;
    assert_eq!(plain.number("CurrentChill"), Some(30.0));

    // Two stacks of chill count twice (`CalcPerform.lua:3282`).
    let stacking = r#"<Input name="customMods" string="Targets can be affected by two of your Chills at the same time"/>
<Input name="ChillStacks" number="2"/>"#;
    let out = run(
        &FIRE,
        &support(&["Spell"], &[]),
        &format!("{BARE_ENEMY}{chilled}{stacking}"),
    )?;
    assert_eq!(out.number("CurrentChill"), Some(60.0));

    // Asphyxia's Wrath: chill magnitude also raises the damage the enemy takes.
    let wrath = r#"<Input name="customMods" string="Enemies Chilled by your Hits have Damage taken increased by Chill Effect"/>"#;
    let base = run(
        &FIRE,
        &support(&["Spell"], &[]),
        &format!("{BARE_ENEMY}{chilled}"),
    )?;
    let boosted = run(
        &FIRE,
        &support(&["Spell"], &[]),
        &format!("{BARE_ENEMY}{chilled}{wrath}"),
    )?;
    let hit = |out: &CalcOutput| average_hit(out);
    assert!((hit(&boosted)? / hit(&base)? - 1.3).abs() < 1e-9);
    Ok(())
}
