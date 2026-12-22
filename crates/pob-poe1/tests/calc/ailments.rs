//! Ignite, shock, chill, impale, and the ailment sources and avoidance.

use pob_core::CalcMode;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::{Poe1CalcOutput, Poe1GameData, calculate_build, stat_breakdown};
use serde_json::json;

use crate::{Gear, Node, START, Spec, TestResult, build_xml, constants, data, item, run, tree};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, add_flag_aura, add_skill, aura_spec, eval, eval_bundle, eval_main,
    group, set_skill_data, with_skills,
};

#[test]
fn ailments_and_impale_compute_ignite_bleed_poison_impale_and_combined_dps() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &[
                "Quality: 0",
                "Adds 90 to 80 Physical Damage",
                "Adds 100 to 100 Fire Damage",
            ],
        ),
    }];
    let node = Node(
        2,
        "AilmentMaster",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "100% chance to cause Bleeding on Hit",
            "100% chance to Poison on Hit",
            "100% chance to Impale Enemies on Hit",
            "Energy Shield Recharge instead applies to Life",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config: &[
            r#"<Input name="enemyFireResist" number="0"/>"#,
            r#"<Input name="enemyChaosResist" number="0"/>"#,
            r#"<Input name="enemyArmour" number="0"/>"#,
        ],
        ..Spec::default()
    };
    let doc = build_xml(&spec)?;
    let constants = constants()?;
    let input = Poe1GameData {
        tree: &tree(&[START_NODE, node])?,
        data: &data()?,
        constants: &constants,
        parser: crate::parser(),
    };
    let out = calculate_build(
        &doc,
        input.tree,
        input.data,
        input.constants,
        crate::parser(),
    )?;
    for key in [
        "IgniteDPS",
        "BleedDPS",
        "PoisonDPS",
        "TotalPoisonDPS",
        "ImpaleDPS",
        "LifeRecharge",
    ] {
        let b = stat_breakdown(&doc, &input, CalcMode::Effective, key)?.ok_or(key)?;
        assert_eq!(out.stats.get(key), Some(&b.final_value), "{key}");
        assert!(!b.components.is_empty(), "{key}");
    }
    // Base weapon: 100 phys + 100 fire, 1.5 aps, Resolute Technique (100% hit, 0% crit).
    // Strength grants +6% increased Melee Physical Damage -> PhysicalHitAverage = 106,
    // while DoT ailments (ModFlags::DOT | ModFlags::AILMENT) scale off base 100 physical.
    let phys_avg = out.stat("MainHand.PhysicalHitAverage");
    let fire_avg = out.stat("MainHand.FireHitAverage");
    assert_eq!(phys_avg, 106.0);
    assert_eq!(fire_avg, 100.0);
    assert_eq!(out.stat("Speed"), 1.5);
    let total_dps = out.stat("TotalDPS");
    assert_eq!(total_dps, (phys_avg + fire_avg) * 1.5);

    // Ignite: 90% of fire hit per second = 90.0 DPS.
    assert!((out.stat("IgniteDPS") - 90.0).abs() < 1e-6);
    // Bleed (1 max stack): 70% of 100 base phys per second = 70.0 DPS.
    assert!((out.stat("BleedDPS") - 70.0).abs() < 1e-6);
    // Poison: 30% of 100 base phys/s = 30; 2s * 1.5 aps = 3 stacks => 90 TotalPoisonDPS.
    assert!((out.stat("PoisonDPS") - 30.0).abs() < 1e-6);
    assert!((out.stat("TotalPoisonDPS") - 90.0).abs() < 1e-6);
    // Impale: 5 max stacks * 10% stored raw phys (106) * 1.5 aps = 79.5 DPS.
    assert!((out.stat("ImpaleDPS") - phys_avg * 0.5 * 1.5).abs() < 1e-6);
    // CombinedDPS = TotalDPS + ImpaleDPS + IgniteDPS + BleedDPS + TotalPoisonDPS.
    let expected_combined = total_dps
        + out.stat("ImpaleDPS")
        + out.stat("IgniteDPS")
        + out.stat("BleedDPS")
        + out.stat("TotalPoisonDPS");
    assert!((out.stat("CombinedDPS") - expected_combined).abs() < 1e-6);
    let combined =
        stat_breakdown(&doc, &input, CalcMode::Effective, "CombinedDPS")?.ok_or("CombinedDPS")?;
    let component_sum: f64 = combined
        .components
        .iter()
        .filter(|component| component.unit == pob_core::BreakdownUnit::PerSecond)
        .map(|component| component.value)
        .sum();
    assert!((component_sum - expected_combined).abs() < 1e-6);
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
    run(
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
fn ignite_active_stacks_are_not_floored_at_one() -> TestResult {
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
fn crit_ailments_receive_base_50_percent_dot_multiplier() -> TestResult {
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
fn deal_no_chaos_and_deal_no_fire_gate_poison_and_ignite() -> TestResult {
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
fn ailment_avoidance_immunities_and_self_effects() -> TestResult {
    let node = Node(
        2,
        "Avoid",
        "notable",
        &[
            "Cannot be Poisoned",
            "30% chance to Avoid being Ignited",
            "+10% chance to Avoid Elemental Ailments",
            "25% chance to Avoid being Shocked",
        ],
    );
    let out = run(
        &Spec {
            nodes: &[2],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("PoisonAvoidChance"), 100.0);
    assert_eq!(out.stat("IgniteAvoidChance"), 40.0);
    assert_eq!(out.stat("ShockAvoidChance"), 35.0);
    assert_eq!(out.stat("BleedAvoidChance"), 0.0);
    assert_eq!(out.stat("CurseAvoidChance"), 0.0);
    assert_eq!(out.stat("DebuffExpirationModifier"), 100.0);
    assert_eq!(out.stat("SelfIgniteDuration"), 100.0);
    assert_eq!(out.stat("SelfBleedDuration"), 100.0);
    assert_eq!(out.stat("CurseEffectOnSelf"), 100.0);
    assert_eq!(out.stat("ExposureEffectOnSelf"), 100.0);
    assert_eq!(out.stat("SelfShockEffect"), 100.0);
    assert_eq!(out.stat("ArmourDefense"), 0.0);
    assert_eq!(out.stat("LifeCancellableReservation"), 100.0);
    Ok(())
}

fn shock_config(effect: &str) -> [&'static str; 2] {
    [
        r#"<Input name="conditionEnemyShocked" boolean="true"/>"#,
        Box::leak(
            format!(r#"<Input name="conditionShockEffect" number="{effect}"/>"#).into_boxed_str(),
        ),
    ]
}

#[test]
fn configured_shock_is_capped_and_raises_damage_taken_by_the_enemy() -> TestResult {
    let nodes = [START_NODE];
    let plain = run(
        &Spec {
            skill: true,
            ..Spec::default()
        },
        &nodes,
    )?;
    let config = shock_config("25");
    let shocked = run(
        &Spec {
            skill: true,
            config: &config,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(shocked.stat("CurrentShock"), 25.0);
    assert_eq!(shocked.stat("MaximumShock"), 50.0);
    assert_eq!(plain.stat("CurrentShock"), 0.0);
    let ratio = shocked.stat("TotalDPS") / plain.stat("TotalDPS");
    assert!((ratio - 1.25).abs() < 1e-9, "ratio {ratio}");
    let capped_config = shock_config("80");
    let capped = run(
        &Spec {
            skill: true,
            config: &capped_config,
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_eq!(capped.stat("CurrentShock"), 50.0);
    Ok(())
}

pub(in crate::calc) fn skitterbot_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for (id, types) in [
        ("Summon Skitterbots", &["Aura", "Spell"][..]),
        ("TestChillArea", &["Spell", "ChillingArea"][..]),
    ] {
        let mut spec = SkillSpec::spell(id, "dummy_stat", [1.0, 1.0], "Armour");
        spec.types = types;
        add_skill(&mut bundle, &spec)?;
    }
    Ok(bundle)
}

fn ailments(
    skill: &str,
    stats: &'static [&'static str],
) -> Result<(f64, f64), Box<dyn std::error::Error>> {
    let groups = format!(
        "<Skill enabled=\"true\" slot=\"\"><Gem nameSpec=\"{skill}\" skillId=\"{skill}\" \
         level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>"
    );
    let spec = Spec {
        nodes: &[2],
        groups: &groups,
        ..Spec::default()
    };
    let nodes = [START_NODE, Node(2, "Bots", "notable", stats)];
    let out = eval_bundle(&spec, &nodes, &skitterbot_bundle()?)?;
    Ok((out.stat("CurrentChill"), out.stat("CurrentShock")))
}

#[test]
fn skitterbots_guarantee_chill_and_shock_scaled_by_ailment_effect() -> TestResult {
    assert_eq!(ailments("Summon Skitterbots", &[])?, (10.0, 15.0));
    let stats =
        &["30% increased effect of Non-Damaging Ailments inflicted by Summoned Skitterbots"];
    // 10 x 1.3 = 13 and 15 x 1.3 = 19.5, floored to 19.
    assert_eq!(ailments("Summon Skitterbots", stats)?, (13.0, 19.0));
    Ok(())
}

#[test]
fn chilling_area_skills_guarantee_chill() -> TestResult {
    assert_eq!(ailments("TestChillArea", &[])?, (10.0, 0.0));
    Ok(())
}

fn chilling_area() -> SkillSpec<'static> {
    SkillSpec {
        types: &["Spell", "ChillingArea"],
        ..SkillSpec::spell("TestChillArea", "dummy_stat", [1.0, 1.0], "Armour")
    }
}

#[test]
fn buffs_scale_the_chill_of_chilling_areas() -> TestResult {
    let bundle = with_skills(&[
        chilling_area(),
        aura_spec(
            "ChillEffectAura",
            "chill_effect_stat",
            50.0,
            "EnemyChillEffect",
        ),
    ])?;
    let mut value = serde_json::to_value(&bundle)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let aura = skills
        .iter_mut()
        .find(|skill| skill["id"] == "ChillEffectAura")
        .ok_or("missing aura")?;
    aura["stat_sets"][0]["stat_map"]["chill_effect_stat"]["mods"][0]["mod_type"] = json!("INC");
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let chill = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval(&bundle, groups, &[START_NODE], &[])?.stat("CurrentChill"))
    };
    assert_eq!(chill(&group(&["TestChillArea"]))?, 10.0);
    let both = format!(
        "{}{}",
        group(&["TestChillArea"]),
        group(&["ChillEffectAura"])
    );
    assert_eq!(chill(&both)?, 15.0);
    Ok(())
}

fn cold_hit(
    bundle: &GameDataBundle,
    groups: &[&[&str]],
) -> Result<f64, Box<dyn std::error::Error>> {
    let groups: String = groups.iter().map(|gems| group(gems)).collect();
    Ok(eval(bundle, &groups, &[START_NODE], &[])?.stat("ColdHitAverage"))
}

fn bonechill_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let skitterbots = SkillSpec {
        types: &["Aura", "Spell"],
        ..SkillSpec::spell("Summon Skitterbots", "dummy_stat", [1.0, 1.0], "Armour")
    };
    let cold = SkillSpec::spell(
        "ColdSpell",
        "spell_minimum_base_cold_damage",
        [100.0, 100.0],
        "ColdMin",
    );
    let mut bundle = with_skills(&[skitterbots, cold])?;
    let support = SkillSpec::support(
        "BonechillSupport",
        &["Spell"],
        "dummy_stat",
        [1.0, 1.0],
        "Armour",
        "BASE",
    );
    add_skill(&mut bundle, &support)?;
    set_skill_data(
        &mut bundle,
        "BonechillSupport",
        "supportBonechill",
        &json!(true),
    )?;
    Ok(bundle)
}

#[test]
fn bonechill_needs_a_guaranteed_bonechill_chill_source() -> TestResult {
    let bundle = bonechill_bundle()?;
    let plain = cold_hit(&bundle, &[&["ColdSpell"], &["Summon Skitterbots"]])?;
    assert!(plain > 0.0);
    // The chill of the Skitterbots has no Bonechill, so the hit gets no cold damage taken.
    let hit_only = cold_hit(
        &bundle,
        &[&["ColdSpell", "BonechillSupport"], &["Summon Skitterbots"]],
    )?;
    assert_eq!(hit_only, plain);
    let both = cold_hit(
        &bundle,
        &[
            &["ColdSpell", "BonechillSupport"],
            &["Summon Skitterbots", "BonechillSupport"],
        ],
    )?;
    // 10% cold damage taken; damage rounding keeps the ratio from being exact.
    assert!(
        (1.05..1.15).contains(&(both / plain)),
        "ratio {}",
        both / plain
    );
    Ok(())
}

#[test]
fn ignite_base_duration_stacks_and_potential_override_follow_modifiers() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Fire Damage"],
        ),
    }];
    let node = Node(
        2,
        "Voracious Flame",
        "notable",
        &[
            "Hits can't be Evaded",
            "Never deal Critical Strikes",
            "Your Hits always Ignite",
            "Base Ignite Duration is 1 second",
            "You can inflict an additional Ignite on each Enemy",
        ],
    );
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        config: &[
            r#"<Input name="enemyFireResist" number="0"/>"#,
            r#"<Input name="overrideIgniteStackPotential" number="3"/>"#,
        ],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, node])?;
    assert_eq!(out.stat("IgniteDuration"), 1.0);
    assert_eq!(out.stat("IgniteStacksMax"), 2.0);
    assert_eq!(out.stat("IgniteStackPotential"), 1.5);
    Ok(())
}

#[test]
fn ailment_without_any_chance_sets_no_duration_or_effect() -> TestResult {
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 100 to 100 Lightning Damage"],
        ),
    }];
    let node = Node(2, "Calm", "notable", &["Never deal Critical Strikes"]);
    let spec = Spec {
        gear: &gear,
        skill: true,
        nodes: &[2],
        ..Spec::default()
    };
    let out = run(&spec, &[START_NODE, node])?;
    assert_eq!(out.stat("ShockChance"), 0.0);
    // Upstream divides by the zero chance, which makes the damage NaN.
    assert!(!out.stats.contains_key("ShockDuration"));
    assert!(!out.stats.contains_key("ShockEffectMod"));
    Ok(())
}

#[test]
fn only_critical_strikes_inflict_ailments_when_non_critical_strikes_cannot() -> TestResult {
    let base = eval_fire_sword_ignite(&["20% chance to Ignite"])?;
    assert_eq!(base.stat("MainHand.IgniteChanceOnHit"), 20.0);
    let only_crit = eval_fire_sword_ignite(&[
        "20% chance to Ignite",
        "Non-Critical Strikes cannot inflict Ailments",
    ])?;
    assert_eq!(only_crit.stat("MainHand.IgniteChanceOnHit"), 0.0);
    assert_eq!(only_crit.stat("MainHand.IgniteChanceOnCrit"), 100.0);
    assert_eq!(only_crit.stat("MainHand.ShockChanceOnHit"), 0.0);
    Ok(())
}
