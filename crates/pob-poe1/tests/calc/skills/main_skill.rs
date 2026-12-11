//! Main skill selection, level fallback, keyword flags, and full DPS.

use pob_core::mod_db::KeywordFlags;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, item, tree};

use crate::calc::fixtures::{START_NODE, make_gem_def, make_spell_skill, make_spell_support};

fn keyword_test_bundle_and_constants()
-> Result<(GameDataBundle, GameConstantsBundle), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for (id, elem) in [("FireBolt", "Fire"), ("ColdBolt", "Cold")] {
        bundle
            .gems
            .push(serde_json::from_value(make_gem_def(id, false))?);
        bundle
            .skills
            .push(serde_json::from_value(make_spell_skill(id, elem))?);
    }

    let mut consts = constants()?;
    consts.skill_stat_map.insert(
        "support_fire_keyword_more".to_owned(),
        serde_json::from_value(json!({
            "skill_flag": null, "base": null, "value": null,
            "mult": null, "div": null, "groups": [],
            "mods": [{
                "tags": [], "flags": 0,
                "keyword_flags": KeywordFlags::FIRE.bits(),
                "name": "Damage", "mod_type": "MORE", "value": null
            }]
        }))?,
    );
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("FireKwSupport", true))?);
    bundle
        .skills
        .push(serde_json::from_value(make_spell_support(
            "FireKwSupport",
            "support_fire_keyword_more",
        ))?);
    // Round-trip through JSON so `GameDataBundle`'s internal lookup indices include added entries.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    Ok((bundle, consts))
}

#[test]
fn main_skill_level_fallback_and_elemental_keyword_flags() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let run_gem = |name: &str| -> Result<f64, Box<dyn std::error::Error>> {
        // Request level="20" (only levels 1-2 exist) -> must fall back to level 2 (25 base).
        let group = format!(
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"{name}\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             <Gem nameSpec=\"FireKwSupport\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             </Skill>"
        );
        let spec = Spec {
            groups: &group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        };
        Ok(calculate_build_with_constants(
            &build_xml(&spec)?,
            &tree(&[START_NODE])?,
            &bundle,
            Some(&consts),
        )?
        .stat("FireHitAverage"))
    };

    // ColdBolt lacks KeywordFlags::FIRE: gets level 2 fallback (25) without the 100% MORE bonus.
    assert_eq!(run_gem("ColdBolt")?, 25.0);
    // FireBolt carries KeywordFlags::FIRE: gets level 2 fallback (25) * 2.0 = 50.
    assert_eq!(run_gem("FireBolt")?, 50.0);
    Ok(())
}

#[test]
fn main_skill_resolves_and_full_dps_counts_multiple_skills() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "RT",
            "keystone",
            &["Hits can't be Evaded", "Never deal Critical Strikes"],
        ),
    ];
    // Disabled main group (group 1) still resolves; group 2 contributes to FullDPS.
    let disabled_main = "<Skill enabled=\"false\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"Weapon 1\">\
                         <Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                         </Skill>\
                         <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                         <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"3\"/>\
                         <Gem nameSpec=\"ColdBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"2\"/>\
                         </Skill>";
    let out = calculate_build_with_constants(
        &build_xml(&Spec {
            gear: &gear,
            nodes: &[2],
            groups: disabled_main,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        })?,
        &tree(&nodes)?,
        &bundle,
        Some(&consts),
    )?;
    // TestStrike (106 * 1.5 = 159) resolves even when group 1 is disabled.
    assert_eq!(out.stat("TotalDPS"), 159.0);
    // FullDPS evaluates BOTH FireBolt (10 * 3 = 30) and ColdBolt (10 * 2 = 20) = 50.
    assert_eq!(out.stat("FullDPS"), 50.0);

    // Main group with no gems still computes FullDPS from group 2, and OOB mainSocketGroup
    // clamps.
    let empty_main = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"\"/>\
                      <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                      <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"4\"/>\
                      </Skill>";
    let empty_doc = build_xml(&Spec {
        groups: empty_main,
        config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
        ..Spec::default()
    })?;
    let empty_out =
        calculate_build_with_constants(&empty_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(empty_out.stat("TotalDPS"), 0.0);
    assert_eq!(empty_out.stat("FullDPS"), 40.0);

    let mut oob_doc = empty_doc;
    oob_doc.meta.main_socket_group = 99;
    let oob_out = calculate_build_with_constants(&oob_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(oob_out.stat("TotalDPS"), 10.0);
    assert_eq!(oob_out.stat("FullDPS"), 40.0);
    Ok(())
}

#[test]
fn tornado_hit_time_override_sets_hit_rate_and_scales_dps_by_stage_count() -> TestResult {
    let mut bundle = data()?;
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("TornadoAltY", false))?);
    let mut skill = make_spell_skill("TornadoAltY", "Fire");
    skill["stat_sets"][0]["constant_stats"] = json!([
        {"key": "tornado_base_damage_interval_ms", "value": 250.0},
        {"key": "number_of_tornados_allowed", "value": 3.0}
    ]);
    let mapping = |name: &str, mod_type: &str, value: serde_json::Value, div: serde_json::Value| {
        json!({
            "skill_flag": null, "base": null, "value": null, "mult": null, "div": div,
            "groups": [],
            "mods": [{"name": name, "mod_type": mod_type, "value": value, "flags": 0,
                      "keyword_flags": 0, "tags": []}]
        })
    };
    skill["stat_sets"][0]["stat_map"] = json!({
        "tornado_base_damage_interval_ms":
            mapping("SkillData", "LIST", json!({"key": "damageInterval"}), json!(1000)),
        "number_of_tornados_allowed": mapping(
            "Multiplier:TornadoofElementalTurbulenceMaxStages",
            "BASE",
            json!(null),
            json!(null),
        ),
    });
    bundle.skills.push(serde_json::from_value(skill)?);
    // Round-trip through JSON so the bundle indices include the added entries.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;

    let group = r#"<Skill enabled="true" mainActiveSkill="1" slot="">
        <Gem nameSpec="TornadoAltY" skillId="TornadoAltY" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#;
    let out = eval_fire_spell_group(&bundle, group)?;
    // The damage interval of 0.25 seconds replaces the cast rate, and three tornados hit.
    assert_eq!(out.stat("HitTime"), 0.25);
    assert_eq!(out.stat("HitSpeed"), 4.0);
    assert!((out.stat("TotalDPS") - out.stat("AverageDamage") * 4.0 * 3.0).abs() < 1e-9);
    Ok(())
}

fn eval_fire_spell_group(
    bundle: &GameDataBundle,
    groups: &str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        groups,
        config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
        ..Spec::default()
    };
    Ok(calculate_build_with_constants(
        &build_xml(&spec)?,
        &tree(&[START_NODE])?,
        bundle,
        Some(&constants()?),
    )?)
}

#[test]
fn flameblast_saved_stage_count_clamps_and_defaults_to_max() -> TestResult {
    let mut bundle = data()?;
    let mut skill = make_spell_skill("Flameblast", "Fire");
    skill["base_mods"] = json!([
        {"name": "Multiplier:FlameblastMaxStages", "mod_type": "BASE", "value": 10.0, "flags": 0, "keyword_flags": 0, "tags": []},
        {"name": "Damage", "mod_type": "MORE", "value": 110.0, "flags": 0, "keyword_flags": 0,
         "tags": [{"type": "Multiplier", "var": "FlameblastStageAfterFirst"}]}
    ]);
    bundle.skills.push(serde_json::from_value(skill)?);
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;

    let run = |stage_attr: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let group = format!(
            r#"<Skill enabled="true" mainActiveSkill="1" slot="">
                <Gem nameSpec="Flameblast" skillId="Flameblast" level="1" quality="0" enabled="true" count="1"{stage_attr}/>
            </Skill>"#
        );
        Ok(eval_fire_spell_group(&bundle, &group)?.stat("FireHitAverage"))
    };

    let one = run(r#" skillStageCount="1""#)?;
    let zero = run(r#" skillStageCount="0""#)?;
    let two = run(r#" skillStageCount="2""#)?;
    let default_max = run("")?;
    let over_max = run(r#" skillStageCount="20""#)?;

    assert!((zero - one).abs() < 1e-6, "zero={zero}, one={one}");
    assert!((two - one * 2.1).abs() < 1e-6, "two={two}, one={one}");
    assert!(
        (default_max - one * 10.9).abs() < 1e-6,
        "default_max={default_max}, one={one}"
    );
    assert!(
        (over_max - default_max).abs() < 1e-6,
        "over_max={over_max}, default_max={default_max}"
    );
    Ok(())
}

#[test]
fn disable_skill_and_enable_skill_gate_main_skill_full_dps_and_minion_full_dps() -> TestResult {
    let (mut bundle, mut consts) = keyword_test_bundle_and_constants()?;
    // Add two travel spells and a summoning spell with a friendly minion.
    for id in ["Dash", "FlameDash"] {
        let mut skill = make_spell_skill(id, "Fire");
        skill["skill_types"] = json!(["Spell", "Damage", "Fire", "Travel"]);
        bundle
            .gems
            .push(serde_json::from_value(make_gem_def(id, false))?);
        bundle.skills.push(serde_json::from_value(skill)?);
    }
    let mut summon_skill = make_spell_skill("SummonGate", "Fire");
    summon_skill["skill_types"] = json!(["Spell", "Minion", "CreatesMinion"]);
    summon_skill["minion_list"] = json!(["GateMinion"]);
    summon_skill["stat_sets"] = json!([{"base_flags": [], "stat_map": {}, "stat_keys": [], "constant_stats": [], "levels": []}]);
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("SummonGate", false))?);
    bundle.skills.push(serde_json::from_value(summon_skill)?);
    let mut val = serde_json::to_value(&bundle)?;
    val["minions"] = json!({
        "GateMinion": {
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "base_damage_ignores_attack_speed": false, "hostile": false,
            "name": "Gate Minion", "life": 1.0, "damage": 1.0, "damage_spread": 0.0,
            "attack_time": 1.0, "skill_list": ["TestStrike"], "mod_list": []
        }
    });
    bundle = serde_json::from_value(val)?;
    let mut cval = serde_json::to_value(&consts)?;
    cval["monster_tables"]["monsterAllyDamageTable"] = json!(vec![100.0; 100]);
    cval["monster_tables"]["monsterAllyLifeTable"] = json!(vec![100.0; 100]);
    consts = serde_json::from_value(cval)?;

    let nodes = [
        START_NODE,
        Node(2, "NoSpells", "notable", &["Your Spells are disabled"]),
        Node(
            3,
            "OnlyDash",
            "notable",
            &["Travel Skills other than Dash are Disabled"],
        ),
    ];
    let run_group = |groups: &str,
                     alloc: &[u32]|
     -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: alloc,
            groups,
            config: &[
                r#"<Input name="enemyFireResist" number="0"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        };
        Ok(calculate_build_with_constants(
            &build_xml(&spec)?,
            &tree(&nodes)?,
            &bundle,
            Some(&consts),
        )?)
    };

    // Active spell disabled by `DisableSkill`: keeps GemLevel metadata, emits zero DPS.
    let spell = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
        <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    assert!(run_group(spell, &[])?.stat("TotalDPS") > 0.0);
    let disabled_spell = run_group(spell, &[2])?;
    assert_eq!(disabled_spell.stat("GemLevel"), 1.0);
    assert_eq!(disabled_spell.stat("TotalDPS"), 0.0);
    assert_eq!(disabled_spell.stat("CombinedDPS"), 0.0);
    assert_eq!(disabled_spell.stat("FullDPS"), 0.0);

    // `EnableSkill` overrides `DisableSkill` for Dash, while FlameDash stays disabled.
    let dash = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
        <Gem nameSpec=\"Dash\" skillId=\"Dash\" level=\"1\" quality=\"0\" enabled=\"true\" \
        count=\"1\"/></Skill>";
    let flame_dash = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" \
        slot=\"\"><Gem nameSpec=\"FlameDash\" skillId=\"FlameDash\" level=\"1\" quality=\"0\" \
        enabled=\"true\" count=\"1\"/></Skill>";
    assert!(run_group(dash, &[3])?.stat("TotalDPS") > 0.0);
    assert_eq!(run_group(flame_dash, &[3])?.stat("TotalDPS"), 0.0);
    assert_eq!(run_group(flame_dash, &[3])?.stat("FullDPS"), 0.0);

    // Disabled summoning spell does not emit minion Full DPS.
    let summon = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" \
        slot=\"\"><Gem nameSpec=\"SummonGate\" skillId=\"SummonGate\" level=\"1\" quality=\"0\" \
        enabled=\"true\" count=\"1\"/></Skill>";
    assert!(run_group(summon, &[])?.stat("FullDPS") > 0.0);
    assert_eq!(run_group(summon, &[2])?.stat("FullDPS"), 0.0);
    Ok(())
}
