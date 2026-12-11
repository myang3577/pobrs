//! Damage over time: skill dot scaling, flags, and shared dot fixtures.

use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

mod bleed_impale;
mod full_dps;
mod hands;
mod poison_ignite;

use crate::calc::fixtures::{eval_main, mapping_entry, set_skill_data};
use crate::{Gear, Node, START, Spec, TestResult, aura_gem, constants, data, item, stat_set};

pub(in crate::calc) fn add_dot_spell(
    bundle: &mut GameDataBundle,
    consts: &mut Poe1Constants,
    id: &str,
    types: &[&str],
    stat_key: &str,
    extra_keys: &[&str],
) -> TestResult {
    consts.skill_stat_map.insert(
        "spell_damage_modifiers_apply_to_skill_dot".to_owned(),
        mapping_entry(
            "SkillData",
            "LIST",
            &json!({"key": "dotIsSpell", "value": true}),
            0,
            &json!([]),
        )?,
    );
    let mut keys = vec![stat_key];
    keys.extend_from_slice(extra_keys);
    let vals: Vec<f64> = std::iter::once(6000.0)
        .chain(std::iter::repeat_n(1.0, extra_keys.len()))
        .collect();
    let mut sets = stat_set(stat_key, [6000.0, 6000.0]);
    sets[0]["base_flags"] = json!(crate::skill_flags(types));
    sets[0]["stat_keys"] = json!(keys);
    sets[0]["levels"][0]["stat_interpolation"] = json!(vec![1u8; keys.len()]);
    sets[0]["levels"][0]["values"] = json!(vals);
    bundle
        .gems
        .push(serde_json::from_value(aura_gem(id, false))?);
    bundle.skills.push(serde_json::from_value(pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": types,
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": 5.0,
            "damage_effectiveness": 1.0, "base_multiplier": null,
            "attack_speed_multiplier": null, "cooldown": null,
            "stored_uses": null, "cost": {}, "reservation": {}}],
        "stat_sets": sets
    })))?);
    Ok(())
}

pub(in crate::calc) const ZERO_RESIST: [&str; 2] = [
    r#"<Input name="enemyLightningResist" number="0"/>"#,
    r#"<Input name="enemyChaosResist" number="0"/>"#,
];

pub(in crate::calc) fn dot_group(slot: &str, count: u32) -> String {
    format!(
        "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"{slot}\">\
         <Gem nameSpec=\"LightningDot\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"{count}\"/>\
         </Skill>"
    )
}

pub(in crate::calc) fn dot_bundle()
-> Result<(GameDataBundle, Poe1Constants), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let mut consts = constants()?;
    consts.skill_stat_map.insert(
        "test_dot_can_stack".to_owned(),
        mapping_entry("DotCanStack", "FLAG", &json!(true), 0, &json!([]))?,
    );
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "LightningDot",
        &["Spell", "DamageOverTime", "Lightning"],
        "base_lightning_damage_to_deal_per_minute",
        &["test_dot_can_stack"],
    )?;
    // Stacking damage over time deals its damage for its whole duration with each use. The
    // duration of one second lasts 31 server ticks.
    set_skill_data(&mut bundle, "LightningDot", "duration", &json!(1.0))?;
    if let Some(skill) = bundle.skills.last_mut() {
        skill.cast_time = Some(31.0 * 0.033);
    }
    Ok((bundle, consts))
}

#[test]
fn skill_dot_scales_with_elemental_respects_dot_is_flags_and_deal_no() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "FlameWall",
        &["Spell", "Area", "DamageOverTime", "Fire"],
        "base_fire_damage_to_deal_per_minute",
        &["spell_damage_modifiers_apply_to_skill_dot"],
    )?;
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "Bane",
        &["Spell", "Area", "DamageOverTime", "Chaos"],
        "base_chaos_damage_to_deal_per_minute",
        &["spell_damage_modifiers_apply_to_skill_dot"],
    )?;
    set_skill_data(&mut bundle, "FlameWall", "dotIsArea", &json!(true))?;
    let tree_nodes = [
        Node(START, "Marauder", "class_start", &[]),
        Node(
            2,
            "DotScalers",
            "notable",
            &[
                "100% increased Elemental Damage",
                "50% increased Spell Damage",
                "50% increased Area Damage",
                "100% increased Damage with Hits",
            ],
        ),
        Node(3, "NoFire", "notable", &["Deal no Non-Physical Damage"]),
    ];
    let fw_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                    <Gem nameSpec=\"FlameWall\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                    </Skill>";
    let fw = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: fw_group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    assert!((fw.stat("TotalDot") - 300.0).abs() < 1e-6);

    let fw_blocked = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2, 3],
            groups: fw_group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    assert_eq!(fw_blocked.stat("TotalDot"), 0.0);

    let bane_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                      <Gem nameSpec=\"Bane\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                      </Skill>";
    let bane = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: bane_group,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        },
        &tree_nodes,
    )?;
    assert!((bane.stat("TotalDot") - 150.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn pure_dot_skill_does_not_deal_hit_damage_from_added_flat() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "PureDot",
        &["Spell", "DamageOverTime", "Chaos"],
        "base_chaos_damage_to_deal_per_minute",
        &[],
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage to Spells"],
        ),
    }];
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"PureDot\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            groups: group,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[])],
    )?;
    assert_eq!(out.stat("FireHitAverage"), 0.0);
    assert_eq!(out.stat("AverageHit"), 0.0);
    assert_eq!(out.stat("TotalDPS"), 0.0);
    assert!((out.stat("TotalDot") - 100.0).abs() < 1e-6);
    assert!((out.stat("ChaosDot") - 100.0).abs() < 1e-6);
    assert!((out.stat("ChaosDotEffMult") - 1.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn physical_skill_dot_emits_physical_dot_and_eff_mult() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_dot_spell(
        &mut bundle,
        &mut consts,
        "ExsanguinateTest",
        &["Spell", "DamageOverTime", "Physical"],
        "base_physical_damage_to_deal_per_minute",
        &[],
    )?;
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"ExsanguinateTest\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: group,
            config: &[
                r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
                r#"<Input name="conditionShockEffect" number="20"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[])],
    )?;
    assert!((out.stat("PhysicalDotEffMult") - 1.2).abs() < 1e-6);
    assert!((out.stat("PhysicalDot") - 120.0).abs() < 1e-6);
    assert!((out.stat("TotalDot") - 120.0).abs() < 1e-6);
    Ok(())
}
