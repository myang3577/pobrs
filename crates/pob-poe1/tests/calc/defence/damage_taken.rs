//! Damage taken, reflect, bypass, and stun modifiers.

use serde_json::json;

use crate::{Node, START, Spec, TestResult, constants, data, run, run_with_constants};

use crate::calc::ailments::skitterbot_bundle;
use crate::calc::fixtures::{
    START_NODE, add_flag_aura, assert_close, check_near, eval_bundle, eval_main, run_with_mods,
    with_mods,
};

const WARD: Node = Node(2, "Ward", "notable", &["+100 to Ward"]);

#[test]
fn penetration_immunity_only_changes_the_named_hit_multipliers() -> TestResult {
    let config = [
        r#"<Input name="enemyFirePen" number="20"/>"#,
        r#"<Input name="enemyColdPen" number="20"/>"#,
        r#"<Input name="enemyLightningPen" number="20"/>"#,
    ];
    for (lines, expected) in [
        (&["Fire Resistance cannot be Penetrated"], [1.6, 1.8, 1.8]),
        (&["Elemental Resistances cannot be Penetrated"], [1.6; 3]),
    ] {
        let out = run_with_constants(
            &Spec {
                config: &config,
                nodes: &[2],
                ..Spec::default()
            },
            &[
                START_NODE,
                Node(2, "Penetration Immunity", "notable", lines),
            ],
        )?;
        for (kind, expected) in ["Fire", "Cold", "Lightning"].into_iter().zip(expected) {
            assert_close(out.stat(&format!("{kind}ResistTakenHitMulti")), expected);
            assert_eq!(out.stat(&format!("{kind}EnemyPen")), 20.0);
        }
    }
    Ok(())
}

#[test]
fn fortify_duration_uses_the_main_skills_linked_modifiers() -> TestResult {
    use crate::calc::fixtures::{SkillSpec, add_skill, group, mapping_entry};

    let mut bundle = data()?;
    let support = SkillSpec::support(
        "FortifySupport",
        &["Attack"],
        "fortify_duration_+%",
        [30.0, 30.0],
        "FortifyDuration",
        "INC",
    );
    add_skill(&mut bundle, &support)?;
    let config = [r#"<Input name="buffFortification" boolean="true"/>"#];
    let measure = |bundle: &_, gems: &[&str]| {
        eval_bundle(
            &Spec {
                groups: &group(gems),
                config: &config,
                ..Spec::default()
            },
            &[START_NODE],
            bundle,
            true,
        )
        .map(|out| out.stat("FortifyDuration"))
    };
    let linked = ["TestStrike", "FortifySupport"];
    assert_close(measure(&bundle, &["TestStrike"])?, 6.0);
    assert_close(measure(&bundle, &linked)?, 7.8);
    let stat = bundle
        .skills
        .last_mut()
        .and_then(|s| s.stat_sets[0].stat_map.get_mut(support.stat_key))
        .ok_or("missing Fortify duration stat")?;
    stat.mods
        .extend(mapping_entry("FortifyDuration", "OVERRIDE", &json!(10), 0, &json!([]))?.mods);
    assert_close(measure(&bundle, &linked)?, 13.0);
    Ok(())
}

#[test]
fn doubled_energy_shield_leech_does_not_stack() -> TestResult {
    const DOUBLED: &str = "Maximum Recovery per Energy Shield Leech is Doubled";
    let nodes = [
        START_NODE,
        crate::calc::fixtures::ENERGY_SHIELD,
        Node(3, "Leech", "notable", &[DOUBLED, DOUBLED]),
    ];
    let out = run_with_constants(
        &Spec {
            nodes: &[2, 3],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_close(
        out.stat("MaxEnergyShieldLeechInstance"),
        out.stat("EnergyShield") * 0.2,
    );
    Ok(())
}

#[test]
fn full_life_loss_prevention_keeps_the_pools_out_of_the_output() -> TestResult {
    let out = with_mods(&[("LifeLossPrevented", "BASE", json!(100.0))], &[])?;
    assert!(!out.stats.contains_key("LifeHitPool"));
    assert!(!out.stats.contains_key("PhysicalTotalHitPool"));
    assert!(!out.stats.contains_key("sharedMoMHitPool"));
    for (name, value) in &out.stats {
        assert!(value.is_finite(), "{name} is not finite");
    }
    Ok(())
}

#[test]
fn ward_bypass_is_clamped() -> TestResult {
    let run_ward = |bypass: f64| {
        let spec = Spec {
            nodes: &[2],
            ..Spec::default()
        };
        run_with_mods(
            data()?,
            &[("WardBypass", "BASE", json!(bypass))],
            &spec,
            &[START_NODE, WARD],
        )
    };
    let none = run_ward(0.0)?;
    assert_eq!(none.stat("Ward"), 100.0);
    let full = run_ward(100.0)?;
    let over = run_ward(150.0)?;
    // Ward gives nothing against damage that bypasses it fully.
    assert_close(
        over.stat("PhysicalTotalHitPool"),
        full.stat("PhysicalTotalHitPool"),
    );
    assert!(full.stat("PhysicalTotalHitPool").is_finite());
    assert_eq!(
        none.stat("PhysicalTotalHitPool") - full.stat("PhysicalTotalHitPool"),
        100.0
    );
    Ok(())
}

#[test]
fn zero_damage_never_stuns() -> TestResult {
    let no_damage = [
        r#"<Input name="enemyIsBoss" string="None"/>"#,
        r#"<Input name="enemyPhysicalDamage" number="0"/>"#,
    ];
    let mods = [
        ("StunThresholdBasedOnManaInsteadOfLife", "FLAG", json!(true)),
        ("StunThresholdManaPercent", "BASE", json!(0.0)),
    ];
    let out = with_mods(&mods, &no_damage)?;
    assert_eq!(out.stat("StunThreshold"), 0.0);
    assert_eq!(out.stat("totalTakenHit"), 0.0);
    assert_eq!(out.stat("SelfStunChance"), 0.0);
    let hit = with_mods(&mods, &[r#"<Input name="enemyIsBoss" string="None"/>"#])?;
    assert!(hit.stat("totalTakenHit") > 0.0);
    assert_eq!(hit.stat("SelfStunChance"), 100.0);
    Ok(())
}

#[test]
fn sirus_meteor_preset_converts_physical_damage_as_spell_damage() -> TestResult {
    let config = [
        r#"<Input name="presetBossSkills" string="Sirus Meteor"/>"#,
        r#"<Input name="enemyDamageType" string="DamageOverTime"/>"#,
        r#"<Input name="enemyDamageRollRange" number="0"/>"#,
        r#"<Input name="enemyCritChance" number="0"/>"#,
    ];
    let mut consts = constants()?;
    consts.monster_tables.insert(
        "monsterPhysConversionMultiTable".to_owned(),
        vec![20.0; 100],
    );
    let out = eval_main(
        &data()?,
        &consts,
        &Spec {
            config: &config,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    // The level table gives 100 base damage, and the minimum Meteor roll gives 2818.
    assert_close(out.stat("PhysicalEnemyDamage"), 704.5);
    assert_close(out.stat("ChaosEnemyDamage"), 704.5);
    assert_close(out.stat("FireEnemyDamage"), 845.4);
    assert_close(out.stat("LightningEnemyDamage"), 845.4);
    Ok(())
}

#[test]
fn shaper_of_flames_converts_enemy_damage_only_while_ignited() -> TestResult {
    const SHAPER: Node = Node(
        2,
        "Shaper of Flames",
        "notable",
        &["Enemies Ignited by you have 40% of Physical Damage they deal Converted to Fire"],
    );
    for (ignited, physical, fire, total) in [
        ("false", 1000.0, 200.0, 1200.0),
        ("true", 600.0, 1000.0, 1600.0),
    ] {
        let condition = format!(r#"<Input name="conditionEnemyIgnited" boolean="{ignited}"/>"#);
        let out = run_with_constants(
            &Spec {
                nodes: &[2],
                config: &[
                    &condition,
                    r#"<Input name="enemyPhysicalDamage" number="1000"/>"#,
                    r#"<Input name="enemyFireDamage" number="100"/>"#,
                    r#"<Input name="enemyCritChance" number="0"/>"#,
                    r#"<Input name="customMods" string="Nearby Enemies have 100% increased Fire Damage"/>"#,
                ],
                ..Spec::default()
            },
            &[START_NODE, SHAPER],
        )?;
        assert_close(out.stat("PhysicalEnemyDamage"), physical);
        assert_close(out.stat("FireEnemyDamage"), fire);
        assert_close(out.stat("totalEnemyDamageIn"), 1100.0);
        assert_close(out.stat("totalEnemyDamage"), total);
    }
    Ok(())
}

#[test]
fn pyroshock_clasp_converts_enemy_damage_while_skills_shock_the_enemy() -> TestResult {
    const CLASP: Node = Node(
        2,
        "Pyroshock Clasp",
        "notable",
        &["Enemies Shocked by you have 40% of Physical Damage they deal Converted to Lightning"],
    );
    let bots = "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"Summon Skitterbots\" \
                skillId=\"Summon Skitterbots\" level=\"1\" quality=\"0\" enabled=\"true\" \
                count=\"1\"/></Skill>";
    for (groups, physical, lightning) in [("", 1000.0, 0.0), (bots, 600.0, 400.0)] {
        let spec = Spec {
            nodes: &[2],
            groups,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="1000"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        };
        let out = eval_bundle(&spec, &[START_NODE, CLASP], &skitterbot_bundle()?, true)?;
        assert_close(out.stat("PhysicalEnemyDamage"), physical);
        assert_close(out.stat("LightningEnemyDamage"), lightning);
    }
    Ok(())
}

#[test]
fn reflected_damage_taken_uses_the_upstream_names() -> TestResult {
    let all = with_mods(&[("ReflectedDamageTaken", "INC", json!(50.0))], &[])?;
    for kind in ["Physical", "Fire", "Chaos"] {
        assert_close(all.stat(&format!("{kind}TakenReflect")), 1.5);
    }
    let fire = with_mods(&[("FireReflectedDamageTaken", "INC", json!(-100.0))], &[])?;
    assert_eq!(fire.stat("FireTakenReflect"), 0.0);
    assert_eq!(fire.stat("ColdTakenReflect"), 1.0);
    let elemental = with_mods(
        &[("ElementalReflectedDamageTaken", "MORE", json!(-50.0))],
        &[],
    )?;
    assert_close(elemental.stat("LightningTakenReflect"), 0.5);
    assert_eq!(elemental.stat("PhysicalTakenReflect"), 1.0);
    Ok(())
}

#[test]
fn damage_over_time_has_no_hit_stats() -> TestResult {
    let config = |kind: &'static str| {
        [
            format!(r#"<Input name="enemyDamageType" string="{kind}"/>"#),
            r#"<Input name="enemyFirePen" number="10"/>"#.to_owned(),
            r#"<Input name="enemyPhysicalOverwhelm" number="20"/>"#.to_owned(),
        ]
    };
    let run_kind = |kind: &'static str| {
        let inputs = config(kind);
        let refs: Vec<&str> = inputs.iter().map(String::as_str).collect();
        with_mods(&[], &refs)
    };
    let hit = run_kind("Melee")?;
    assert_eq!(hit.stat("FireEnemyPen"), 10.0);
    assert_eq!(hit.stat("PhysicalEnemyOverwhelm"), 20.0);
    assert!(hit.stat("totalEnemyDamageIn") > 0.0);
    assert!(hit.stats.contains_key("EnemyCritChance"));

    let dot = run_kind("DamageOverTime")?;
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        assert_eq!(dot.stat(&format!("{kind}EnemyPen")), 0.0);
        assert_eq!(dot.stat(&format!("{kind}EnemyOverwhelm")), 0.0);
        assert_eq!(dot.stat(&format!("{kind}EnemyDamage")), 0.0);
        assert!(dot.stats.contains_key(&format!("{kind}EnemyDamageMult")));
    }
    assert_eq!(dot.stat("totalEnemyDamageIn"), 0.0);
    assert_eq!(dot.stat("totalEnemyDamage"), 0.0);
    assert_eq!(dot.stat("totalTakenHit"), 0.0);
    assert_eq!(dot.stat("SelfStunChance"), 0.0);
    assert!(!dot.stats.contains_key("EnemyCritChance"));
    assert!(!dot.stats.contains_key("EnemyCritEffect"));
    Ok(())
}

#[test]
fn flat_damage_taken_uses_the_typed_spell_projectile_name() -> TestResult {
    let mods = [("FireDamageTakenFromSpellProjectiles", "BASE", json!(-10.0))];
    let config = |kind: &'static str| format!(r#"<Input name="enemyDamageType" string="{kind}"/>"#);
    let projectile = config("SpellProjectile");
    let out = with_mods(&mods, &[&projectile])?;
    assert_eq!(out.stat("FiretakenFlat"), -10.0);
    assert_eq!(out.stat("ColdtakenFlat"), 0.0);
    let average = config("Average");
    let out = with_mods(&mods, &[&average])?;
    assert_eq!(out.stat("FiretakenFlat"), -2.5);
    Ok(())
}

#[test]
fn energy_shield_bypass_override_counts_as_bypass() -> TestResult {
    let plain = with_mods(&[], &[])?;
    assert_eq!(plain.flags.get("AnyBypass"), Some(&false));
    let out = with_mods(
        &[("PhysicalEnergyShieldBypass", "OVERRIDE", json!(50.0))],
        &[],
    )?;
    assert_eq!(out.flags.get("AnyBypass"), Some(&true));
    assert_eq!(out.stat("PhysicalEnergyShieldBypass"), 50.0);
    Ok(())
}

/// The `EnemyDamageMult` of the damage types after the config inputs are applied.
fn enemy_damage_mults(config: &[&str]) -> Result<[f64; 3], Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &data()?, true)?;
    Ok(["Physical", "Fire", "Chaos"].map(|kind| out.stat(&format!("{kind}EnemyDamageMult"))))
}

#[test]
fn nearby_enemies_deal_less_damage_lowers_the_enemy_damage_mult() -> TestResult {
    let config = [r#"<Input string="Nearby Enemies deal 20% less Damage" name="customMods"/>"#];
    for mult in enemy_damage_mults(&config)? {
        assert_close(mult, 0.8);
    }
    Ok(())
}

#[test]
fn debilitated_and_maledicted_enemies_deal_ten_percent_less_damage() -> TestResult {
    let debilitated = [r#"<Input boolean="true" name="conditionEnemyDebilitated"/>"#];
    let maledicted = [r#"<Input string="Nearby Enemies have Malediction" name="customMods"/>"#];
    for config in [debilitated, maledicted] {
        for mult in enemy_damage_mults(&config)? {
            assert_close(mult, 0.9);
        }
    }
    Ok(())
}

#[test]
fn spell_dodge_chance_max_is_seeded_to_75() -> TestResult {
    let eval_spell_dodge = |amount: f64| -> Result<f64, Box<dyn std::error::Error>> {
        let mut bundle = data()?;
        let mut consts = constants()?;
        add_flag_aura(
            &mut bundle,
            &mut consts,
            "SpellDodgeAura",
            "spell_dodge_chance_+%",
            "SpellDodgeChance",
            "BASE",
            json!(amount),
        )?;
        let group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                     <Gem nameSpec=\"SpellDodgeAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                     </Skill>";
        let out = eval_main(
            &bundle,
            &consts,
            &Spec {
                groups: group,
                ..Spec::default()
            },
            &[Node(START, "Marauder", "class_start", &[])],
        )?;
        Ok(out.stat("SpellDodgeChance"))
    };
    assert_eq!(eval_spell_dodge(30.0)?, 30.0);
    assert_eq!(eval_spell_dodge(90.0)?, 75.0);
    Ok(())
}

#[test]
fn minimum_fortification_applies_without_fortified_flag() -> TestResult {
    let min_node = Node(2, "MinFort", "notable", &["You have 10 Fortification"]);
    let plain = run_with_constants(&Spec::default(), &[START_NODE])?;
    let fort = run_with_constants(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, min_node],
    )?;
    assert_eq!(fort.stat("FortificationStacks"), 10.0);
    assert_eq!(fort.stat("MinimumFortification"), 10.0);
    assert_eq!(fort.stat("FortificationEffect"), 10.0);
    // -10% DamageTakenWhenHit MORE multiplies hit taken by 0.90.
    check_near(
        fort.stat("PhysicalTakenHit"),
        plain.stat("PhysicalTakenHit") * 0.9,
    );
    Ok(())
}

#[test]
fn fortify_adds_buff_on_self_and_preserves_negative_over_20() -> TestResult {
    let fort_node = Node(
        2,
        "FortBuff",
        "notable",
        &[
            "You have 10 Fortification",
            "Regenerate 16 Life per second per Buff on you",
        ],
    );
    let plain = run(&Spec::default(), &[START_NODE])?;
    let fort = run(
        &Spec {
            nodes: &[2],
            config: &[r#"<Input name="customMods" string="-10 to Maximum Fortification"/>"#],
            ..Spec::default()
        },
        &[START_NODE, fort_node],
    )?;
    // Max stacks = 20 - 10 = 10 -> FortificationStacksOver20 = -10.
    assert_eq!(fort.stat("MaximumFortification"), 10.0);
    assert_eq!(fort.stat("FortificationStacksOver20"), -10.0);
    // Fortification adds 1 to BuffOnSelf -> +16 LifeRegen over plain.
    check_near(fort.stat("LifeRegen"), plain.stat("LifeRegen") + 16.0);
    Ok(())
}

#[test]
fn damage_taken_from_blinded_enemies_reads_the_enemy_condition() -> TestResult {
    let run_with_config = |config: &'static [&'static str]| {
        let spec = Spec {
            nodes: &[2],
            config,
            ..Spec::default()
        };
        let node = Node(
            2,
            "Blind Taken",
            "notable",
            &["20% reduced Damage taken from Blinded Enemies"],
        );
        run_with_constants(&spec, &[START_NODE, node])
    };
    let blinded = run_with_config(&[r#"<Input name="conditionEnemyBlinded" boolean="true"/>"#])?;
    assert_close(blinded.stat("PhysicalTakenHitMult"), 0.8);
    let not_blinded = run_with_config(&[])?;
    assert_close(not_blinded.stat("PhysicalTakenHitMult"), 1.0);
    Ok(())
}
