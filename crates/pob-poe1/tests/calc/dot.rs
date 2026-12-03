//! Damage over time: skill dot scaling, flags, stacking, caps, and enemy damage taken.

use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::calc::fixtures::{START_NODE, add_flag_aura, eval_main, mapping_entry};
use crate::{
    Gear, Node, START, Spec, TestResult, aura_gem, constants, data, item, run_with_constants,
    stat_set,
};

pub(in crate::calc) fn add_dot_spell(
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
-> Result<(GameDataBundle, GameConstantsBundle), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn bleed_moving_and_enemy_physical_reduction() -> TestResult {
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
fn enemy_crushed_increases_bleed_and_impale_damage() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let nodes = [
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
    ];
    let run_with = |crushed: bool| {
        let crushed_input = r#"<Input name="conditionEnemyCrushed" boolean="true"/>"#;
        let mut config = vec![
            r#"<Input name="conditionEnemyMoving" boolean="true"/>"#,
            r#"<Input name="enemyPhysicalReduction" number="30"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ];
        if crushed {
            config.push(crushed_input);
        }
        run_with_constants(
            &Spec {
                gear: &gear,
                skill: true,
                nodes: &[2],
                config: &config,
                ..Spec::default()
            },
            &nodes,
        )
    };
    let plain = run_with(false)?;
    let crushed = run_with(true)?;
    // Crushed lowers 30 percent physical damage reduction to 15, so damage grows by 0.85 / 0.7.
    let ratio = 0.85 / 0.7;
    assert!((crushed.stat("BleedDPS") / plain.stat("BleedDPS") - ratio).abs() < 1e-9);
    assert!((crushed.stat("ImpaleDPS") / plain.stat("ImpaleDPS") - ratio).abs() < 1e-9);
    Ok(())
}

#[test]
fn chaos_poison_chance_zero_chaos_and_dot_cap() -> TestResult {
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

#[test]
fn lightning_skill_dot_is_calculated() -> TestResult {
    let (bundle, consts) = dot_bundle()?;
    let group = dot_group("", 1);
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // 6000 per minute = 100 per second.
    assert!((out.stat("TotalDot") - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn stacking_dot_scales_with_gem_count() -> TestResult {
    assert!((full_dps(&dot_group("", 3), &[], &[])? - 300.0).abs() < 1e-6);
    Ok(())
}

fn full_dps(group: &str, nodes: &[u32], extra: &[Node]) -> Result<f64, Box<dyn std::error::Error>> {
    let (bundle, consts) = dot_bundle()?;
    let mut tree = vec![START_NODE];
    tree.extend(extra.iter().map(|n| Node(n.0, n.1, n.2, n.3)));
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes,
            groups: group,
            config: &ZERO_RESIST,
            ..Spec::default()
        },
        &tree,
    )?;
    Ok(out.stat("FullDPS"))
}

#[test]
fn full_dps_applies_the_cull_multiplier() -> TestResult {
    let cull = Node(
        2,
        "Cull",
        "notable",
        &["Kill Enemies that have 30% or lower Life when Hit by your Skills"],
    );
    let group = dot_group("", 1);
    let culled = full_dps(&group, &[2], &[cull])?;
    assert!((culled - 100.0 * 100.0 / 70.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn inactive_weapon_swap_group_is_excluded_from_dps() -> TestResult {
    assert!((full_dps(&dot_group("Weapon 1", 1), &[], &[])? - 100.0).abs() < 1e-6);
    assert_eq!(full_dps(&dot_group("Weapon 1 Swap", 1), &[], &[])?, 0.0);
    Ok(())
}

#[test]
fn dot_damage_uses_enemy_damage_taken_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "Ignite",
            "notable",
            &[
                "Hits can't be Evaded",
                "Your Hits always Ignite",
                "Never deal Critical Strikes",
            ],
        ),
    ];
    let dps = |config: &[&str]| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            gear: &gear,
            skill: true,
            nodes: &[2],
            config,
            ..Spec::default()
        };
        Ok(eval_main(&data()?, &constants()?, &spec, &nodes)?.stat("IgniteDPS"))
    };
    let resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let shocked = [
        resist,
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        r#"<Input name="conditionShockEffect" number="50"/>"#,
    ];
    let plain = dps(&[resist])?;
    assert!(plain > 0.0);
    assert!((dps(&shocked)? / plain - 1.5).abs() < 1e-6);
    Ok(())
}
