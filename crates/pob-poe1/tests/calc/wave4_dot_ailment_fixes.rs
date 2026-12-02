//! Regression tests for `rev-phase4-wave4` `PoE` 1 P0 `DoT` and ailment fixes
//! (`3.5`-`3.8`, `3.10`).

use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use super::wave3::buffs::mapping_entry;
use super::wave4_defence_cluster_fixes::{add_flag_aura, eval_main};
use crate::{
    Gear, Node, START, Spec, TestResult, aura_gem, constants, data, item, run_with_constants,
    stat_set,
};

pub(super) fn add_dot_spell(
    bundle: &mut GameDataBundle,
    consts: &mut GameConstantsBundle,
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
    sets[0]["stat_keys"] = json!(keys);
    sets[0]["levels"][0]["stat_interpolation"] = json!(vec![1u8; keys.len()]);
    sets[0]["levels"][0]["values"] = json!(vals);
    bundle
        .gems
        .push(serde_json::from_value(aura_gem(id, false))?);
    bundle.skills.push(serde_json::from_value(json!({
        "id": id, "name": id, "is_support": false, "cast_time": 1.0,
        "base_effectiveness": null, "incremental_effectiveness": null,
        "damage_effectiveness": null, "skill_types": types,
        "require_skill_types": [], "add_skill_types": [], "exclude_skill_types": [],
        "levels": [{"level": 1, "level_requirement": 1, "crit_chance": 5.0,
            "damage_effectiveness": 1.0, "base_multiplier": null,
            "attack_speed_multiplier": null, "cooldown": null,
            "stored_uses": null, "cost": {}, "reservation": {}}],
        "stat_sets": sets
    }))?);
    Ok(())
}

fn eval_fire_sword_ignite(
    node_stats: &'static [&'static str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let node = Node(2, "IgniteTest", "notable", node_stats);
    run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), node],
    )
}

#[test]
fn p0_3_5_ignite_active_stacks_are_not_floored_at_one() -> TestResult {
    let out = eval_fire_sword_ignite(&[
        "Hits can't be Evaded",
        "Never deal Critical Strikes",
        "10% chance to Ignite",
    ])?;
    // 1.5 aps * 4.0s * 10% = 0.6 active stacks; 90.0 * 0.6 = 54.0 DPS.
    assert!((out.stat("IgniteDPS") - 54.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn p0_3_6_crit_ailments_receive_base_50_percent_dot_multiplier() -> TestResult {
    let out = eval_fire_sword_ignite(&[
        "Hits can't be Evaded",
        "Your Hits always Ignite",
        "2000% increased Critical Strike Chance",
    ])?;
    assert_eq!(out.stat("CritChance"), 100.0);
    // Base ignite 90.0 * 1.5 (base +50% crit ailment DotMultiplier) = 135.0.
    assert!((out.stat("IgniteDPS") - 135.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn p0_3_7_deal_no_chaos_and_deal_no_fire_gate_poison_and_ignite() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "PhysIgniteAura",
        "phys_can_ignite",
        "PhysicalCanIgnite",
        "FLAG",
        json!(true),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let node = Node(
        2,
        "BrutalityAilments",
        "notable",
        &[
            "Hits can't be Evaded",
            "Your Hits always Ignite",
            "100% chance to Poison on Hit",
            "Deal no Non-Physical Damage",
        ],
    );
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"PhysIgniteAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let zero_res = [
        r#"<Input name="enemyFireResist" number="0"/>"#,
        r#"<Input name="enemyChaosResist" number="0"/>"#,
    ];
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        groups: group,
        config: &zero_res,
        ..Spec::default()
    };
    let out = eval_main(
        &bundle,
        &consts,
        &spec,
        &[Node(START, "Marauder", "class_start", &[]), node],
    )?;
    assert_eq!(out.stat("TotalPoisonDPS"), 0.0);
    assert_eq!(out.stat("IgniteDPS"), 0.0);
    Ok(())
}

#[test]
fn p0_3_8_skill_dot_scales_with_elemental_respects_dot_is_flags_and_deal_no() -> TestResult {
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
fn p0_3_10_pure_dot_skill_does_not_deal_hit_damage_from_added_flat() -> TestResult {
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
    Ok(())
}

#[test]
fn p1_3_20_and_3_25_bleed_moving_and_enemy_physical_reduction() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let mk_nodes = || {
        [
            Node(START, "Marauder", "class_start", &[]),
            Node(
                2,
                "Bleed",
                "notable",
                &[
                    "Hits can't be Evaded",
                    "Never deal Critical Strikes",
                    "100% chance to cause Bleeding on Hit",
                    "100% chance to Impale Enemies on Hit",
                ],
            ),
        ]
    };
    let moving_out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 70.0 * 3.0 (moving +200% MORE) = 210.0.
    assert!((moving_out.stat("BleedDPS") - 210.0).abs() < 1e-6);

    let pdr_out = run_with_constants(
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config: &[
                r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
                r#"<Input name="enemyPhysicalReduction" number="20"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &mk_nodes(),
    )?;
    // 20% enemy PDR reduces Hit, Bleed, and Impale by 20%.
    assert!((pdr_out.stat("PhysicalHitAverage") - 106.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("BleedDPS") - 210.0 * 0.8).abs() < 1e-6);
    assert!((pdr_out.stat("ImpaleDPS") - (106.0 * 0.5 * 1.5 * 0.8)).abs() < 1e-6);
    Ok(())
}

#[test]
fn p1_3_21_and_3_22_chaos_poison_chance_zero_chaos_and_dot_cap() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "ChaosPoisonAura",
        "chaos_poison",
        "ChaosPoisonChance",
        "BASE",
        json!(50.0),
    )?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let node = Node(
        2,
        "PoisonNode",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "50% chance to Poison on Hit",
        ],
    );
    let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                 <Gem nameSpec=\"ChaosPoisonAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                 </Skill>";
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            groups: group,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), node],
    )?;
    // 0 Chaos hit damage => ChaosPoisonChance does not inflate PoisonChance or dilute PoisonDPS.
    assert_eq!(out.stat("PoisonChance"), 50.0);
    assert!((out.stat("PoisonDPS") - 30.0).abs() < 1e-6);

    // 3.22: TotalDotDPS and FullDPS DoT totals cap at 35_791_394.0.
    let big_gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 20000000 to 20000000 Physical Damage",
                "Adds 20000000 to 20000000 Fire Damage",
            ],
        ),
    }];
    let big_node = Node(
        3,
        "BigDots",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "100% chance to cause Bleeding on Hit",
            "100% chance to Poison on Hit",
        ],
    );
    let capped = eval_main(
        &bundle,
        &consts,
        &Spec {
            gear: &big_gear,
            skill: true,
            nodes: &[3],
            config: &[
                r#"<Input name="enemyFireResist" number="0"/>"#,
                r#"<Input name="enemyChaosResist" number="0"/>"#,
                r#"<Input name="enemyArmour" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[Node(START, "Marauder", "class_start", &[]), big_node],
    )?;
    assert_eq!(capped.stat("TotalDotDPS"), 35_791_394.0);
    Ok(())
}
