//! Focused regression tests for `PoE` 1 quadratic `PhysicalMaximumHitTaken`, elemental
//! `*MaximumHitTaken`, `SecondMinimalMaximumHitTaken`, `TotalEHP`, recovery, leech caps, recoup,
//! and per-damage-type EHP internals.

use pob_poe1::calc::Poe1CalcOutput;
use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, constants, data, item, run_with_constants};

use crate::calc::fixtures::{START_NODE, add_flag_aura, assert_close, eval_main};

fn run_no_crit(node: Node) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_with_constants(
        &Spec {
            nodes: &[node.0],
            config: &[r#"<Input name="enemyCritChance" number="0"/>"#],
            ..Spec::default()
        },
        &[START_NODE, node],
    )
}

#[test]
fn quadratic_physical_maximum_hit_taken_matches_exact_armour_formula() -> TestResult {
    // Marauder lvl 1 has 66 Life; +34 Life = 100 Life total.
    // With 1000 Armour and 0% flat DR, solving `hit * (1 - 1000 / (1000 + 5 * hit)) = 100`:
    //   5 * hit^2 - 500 * hit - 100_000 = 0  =>  hit = (500 + 1500) / 10 = 200.
    let node = Node(
        2,
        "ArmourAndLife",
        "notable",
        &["+34 to maximum Life", "+1000 to Armour"],
    );
    let out = run_no_crit(node)?;
    assert_eq!(out.stat("Life"), 100.0);
    assert_eq!(out.stat("Armour"), 1000.0);
    assert_eq!(out.stat("PhysicalMaximumHitTaken"), 200.0);

    // With 20% additional Physical Damage Reduction and 1000 Armour on 100 Life:
    //   a = 5 * 0.8 = 4, b = -0.2 * 1000 - 500 = -700, c = -100_000
    //   raw = (700 + sqrt(490_000 + 1_600_000)) / 8 = floor(268.21) = 268.
    let dr_node = Node(
        3,
        "ArmourLifeAndDR",
        "notable",
        &[
            "+34 to maximum Life",
            "+1000 to Armour",
            "20% additional Physical Damage Reduction",
        ],
    );
    let dr_out = run_no_crit(dr_node)?;
    assert_eq!(dr_out.stat("PhysicalMaximumHitTaken"), 268.0);
    Ok(())
}

#[test]
fn elemental_maximum_hit_taken_and_second_minimal_follow_resistances() -> TestResult {
    // 100 Life, Fire at 75% (+135% over -60% Kitava), Cold at 50% (+110%), Lightning at 0% (+60%),
    // Chaos at -60% (+0%).
    let node = Node(
        4,
        "Resists",
        "notable",
        &[
            "+34 to maximum Life",
            "+135% to Fire Resistance",
            "+110% to Cold Resistance",
            "+60% to Lightning Resistance",
        ],
    );
    let out = run_no_crit(node)?;
    assert_eq!(out.stat("Life"), 100.0);
    assert_eq!(out.stat("FireMaximumHitTaken"), 400.0);
    assert_eq!(out.stat("ColdMaximumHitTaken"), 200.0);
    assert_eq!(out.stat("LightningMaximumHitTaken"), 100.0);
    // Chaos at -60% resist => 100 / 1.6 = 62.5 -> round(62.5) = 63.
    assert_eq!(out.stat("ChaosMaximumHitTaken"), 63.0);
    // Sorted max hits: Phys 100, Chaos 63, Light 100, Cold 200, Fire 400 => 2nd minimal is 100.
    assert_eq!(out.stat("SecondMinimalMaximumHitTaken"), 100.0);
    Ok(())
}

#[test]
fn physical_taken_as_fire_conversion_smooths_physical_max_hit() -> TestResult {
    // 100 Life, 0 Armour, 50% phys taken as fire, 75% fire resist:
    // Taking 100 raw phys deals 50 phys + 50 * 0.25 = 62.5 taken -> max hit ~ 160.
    let node = Node(
        5,
        "Shift",
        "notable",
        &[
            "+34 to maximum Life",
            "+135% to Fire Resistance",
            "50% of Physical Damage from Hits taken as Fire Damage",
        ],
    );
    let out = run_no_crit(node)?;
    let phys_max = out.stat("PhysicalMaximumHitTaken");
    assert!(
        (phys_max - 160.0).abs() <= 1.0,
        "expected PhysicalMaximumHitTaken ~ 160, got {phys_max}"
    );
    Ok(())
}

#[test]
fn total_ehp_combines_pool_block_and_evade_chance() -> TestResult {
    // 100 Life, 50% melee block (Buckler 20% + 30% block node), 0 evasion / Unwavering Stance
    // against 20 melee physical damage with 0% enemy crit.
    let node = Node(
        6,
        "BlockAndPool",
        "notable",
        &[
            "+34 to maximum Life",
            "+30% Chance to Block Attack Damage",
            "Cannot Evade Enemy Attacks",
        ],
    );
    let gear = [Gear {
        slot: "Weapon 2",
        text: item("Buckler", &["Quality: 0"]),
    }];
    let out = run_with_constants(
        &Spec {
            nodes: &[6],
            gear: &gear,
            config: &[
                r#"<Input name="enemyIsBoss" string="None"/>"#,
                r#"<Input name="enemyPhysicalDamage" number="20"/>"#,
                r#"<Input name="enemyDamageType" string="Melee"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert_eq!(out.stat("BlockChance"), 50.0);
    assert_eq!(out.stat("ConfiguredNotHitChance"), 0.0);
    assert_eq!(out.stat("NumberOfDamagingHits"), 5.0);
    assert_eq!(out.stat("NumberOfMitigatedDamagingHits"), 10.0);
    assert_eq!(out.stat("TotalNumberOfHits"), 10.0);
    assert_eq!(out.stat("TotalEHP"), 200.0);
    Ok(())
}

#[test]
fn partial_enemy_damage_preserves_boss_defaults() -> TestResult {
    let mut consts = constants()?;
    let mut val = serde_json::to_value(&consts)?;
    val["misc_constants"]["pinnacleBossDPSMult"] = json!(1.0);
    consts = serde_json::from_value(val)?;
    let bundle = data()?;
    let boss_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="50"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(boss_out.stat("PhysicalEnemyDamage"), 50.0);
    assert_eq!(boss_out.stat("FireEnemyDamage"), 150.0);
    assert_eq!(boss_out.stat("ChaosEnemyDamage"), 60.0);
    assert!(boss_out.stat("totalEnemyDamageIn") > 0.0);
    assert!(boss_out.stat("TotalEHP") > 0.0);

    let none_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            config: &[
                r#"<Input name="enemyIsBoss" string="None"/>"#,
                r#"<Input name="enemyPhysicalDamage" number="50"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(none_out.stat("PhysicalEnemyDamage"), 50.0);
    assert_eq!(none_out.stat("FireEnemyDamage"), 0.0);
    Ok(())
}

#[test]
fn not_hit_100_and_prevented_life_loss_do_not_produce_nan() -> TestResult {
    let mut bundle = data()?;
    let mut consts = constants()?;
    let mut val = serde_json::to_value(&consts)?;
    val["misc_constants"]["DodgeChanceCap"] = json!(100.0);
    consts = serde_json::from_value(val)?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "FullDodgeAura",
        "attack_dodge",
        "AttackDodgeChance",
        "BASE",
        json!(100.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "FullPrevAura",
        "life_loss_prevented",
        "LifeLossPrevented",
        "BASE",
        json!(100.0),
    )?;
    add_flag_aura(
        &mut bundle,
        &mut consts,
        "PartialPrevAura",
        "life_loss_prevented_partial",
        "LifeLossPrevented",
        "BASE",
        json!(30.0),
    )?;

    let dodge_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                       <Gem nameSpec=\"FullDodgeAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                       </Skill>";
    let dodge_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: dodge_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="20"/>"#,
                r#"<Input name="enemyDamageType" string="Melee"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(dodge_out.stat("ConfiguredNotHitChance"), 100.0);
    assert!(!dodge_out.stats.contains_key("TotalEHP"));
    assert!(!dodge_out.stats.contains_key("TotalNumberOfHits"));

    let prev_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                      <Gem nameSpec=\"FullPrevAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                      </Skill>";
    let prev_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: prev_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="500"/>"#,
                r#"<Input name="enemyFireDamage" number="500"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert!(!prev_out.stat("TotalEHP").is_nan());
    assert!(!prev_out.stat("PhysicalMaximumHitTaken").is_nan());

    // 3.14: 100 Life with 30% LifeLossPrevented -> ceil(overkill) and floor(hitPoolRemaining).
    let partial_group = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                         <Gem nameSpec=\"PartialPrevAura\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" enableGlobal1=\"true\"/>\
                         </Skill>";
    let node = Node(2, "LifeNode", "notable", &["+34 to maximum Life"]);
    let partial_out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: partial_group,
            config: &[
                r#"<Input name="enemyPhysicalDamage" number="100"/>"#,
                r#"<Input name="enemyCritChance" number="0"/>"#,
            ],
            ..Spec::default()
        },
        &[START_NODE, node],
    )?;
    assert!((partial_out.stat("NumberOfDamagingHits") - 1.42).abs() < 0.1);
    Ok(())
}

fn eval_lines(
    lines: &'static [&'static str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    run_no_crit(Node(2, "Test", "notable", lines))
}

#[test]
fn recovery_rate_scales_regeneration_and_recoup() -> TestResult {
    let out = eval_lines(&[
        "+34 to maximum Life",
        "Regenerate 10 Life per second",
        "50% increased Life Recovery rate",
        "20% of Damage taken Recouped as Life",
        "10% of Fire Damage taken Recouped as Life",
    ])?;
    assert_eq!(out.stat("Life"), 100.0);
    assert_close(out.stat("LifeRecoveryRateMod"), 1.5);
    assert_eq!(out.stat("ManaRecoveryRateMod"), 1.0);
    assert_close(out.stat("LifeRegen"), 15.0);
    assert_close(out.stat("LifeRegenRecovery"), 15.0);
    assert_close(out.stat("LifeRegenPercent"), 15.0);
    assert_eq!(out.stat("LifeDegen"), 0.0);
    assert_close(out.stat("LifeRecoup"), 30.0);
    assert_close(out.stat("FireLifeRecoup"), 15.0);
    assert_eq!(out.stat("ColdLifeRecoup"), 0.0);
    assert_close(out.stat("anyRecoup"), 45.0);
    Ok(())
}

#[test]
fn recoup_flags_redirect_or_disable_life_recoup() -> TestResult {
    let out = eval_lines(&[
        "20% of Damage taken Recouped as Life",
        "Recoup Energy Shield instead of Life",
    ])?;
    assert_eq!(out.stat("LifeRecoup"), 0.0);
    assert_close(out.stat("EnergyShieldRecoup"), 20.0);
    assert_close(out.stat("anyRecoup"), 20.0);

    let out = eval_lines(&[
        "20% of Damage taken Recouped as Life",
        "You cannot Regenerate or Recoup Life",
    ])?;
    assert_eq!(out.stat("LifeRecoup"), 0.0);
    assert_eq!(out.stat("LifeRegen"), 0.0);
    assert_eq!(out.stat("anyRecoup"), 0.0);
    Ok(())
}

#[test]
fn leech_caps_use_the_upstream_base_rates() -> TestResult {
    let out = eval_lines(&["+34 to maximum Life", "+40 to maximum Mana"])?;
    let (life, mana) = (out.stat("Life"), out.stat("Mana"));
    assert_eq!(out.stat("MaxLifeLeechRatePercent"), 20.0);
    assert_close(out.stat("MaxLifeLeechRate"), life * 0.2);
    assert_close(out.stat("MaxLifeLeechInstance"), life * 0.1);
    assert_close(out.stat("MaxManaLeechRate"), mana * 0.2);
    assert_close(out.stat("MaxManaLeechInstance"), mana * 0.1);
    assert_eq!(out.stat("MaxEnergyShieldLeechRate"), 0.0);
    Ok(())
}

#[test]
fn energy_shield_recharge_and_delay_follow_the_flags() -> TestResult {
    let out = eval_lines(&["+90 to maximum Energy Shield"])?;
    let es = out.stat("EnergyShield");
    assert!(es >= 90.0);
    assert_eq!(
        out.flags.get("EnergyShieldRechargeAppliesToEnergyShield"),
        Some(&true)
    );
    assert_eq!(
        out.flags.get("EnergyShieldRechargeAppliesToLife"),
        Some(&false)
    );
    assert_eq!(out.stat("EnergyShieldRecharge"), (es / 3.0).round());
    assert_eq!(out.stat("EnergyShieldRechargeDelay"), 2.0);
    assert_eq!(out.stat("WardRechargeDelay"), 2.0);

    let out = eval_lines(&[
        "+90 to maximum Energy Shield",
        "Cannot Recharge Energy Shield",
    ])?;
    assert_eq!(
        out.flags.get("EnergyShieldRechargeAppliesToEnergyShield"),
        Some(&false)
    );
    assert_eq!(out.stat("EnergyShieldRecharge"), 0.0);
    assert!(!out.stats.contains_key("EnergyShieldRechargeDelay"));
    Ok(())
}

#[test]
fn damage_taken_modifiers_feed_the_per_type_multipliers() -> TestResult {
    let out = eval_lines(&["10% increased Damage taken", "+40% to Cold Resistance"])?;
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        assert_close(out.stat(&format!("{kind}TakenReflect")), 1.1);
        assert_close(out.stat(&format!("{kind}AttackTakenHitMult")), 1.1);
        assert_close(out.stat(&format!("{kind}SpellTakenHitMult")), 1.1);
        assert_close(out.stat(&format!("{kind}AfterReductionTakenHitMulti")), 1.1);
        let resist = out.stat(&format!("{kind}ResistOverTime"));
        let dot = (1.0 - resist / 100.0) * 1.1;
        assert_close(out.stat(&format!("{kind}TakenDotMult")), dot);
    }
    assert_eq!(
        out.stat("AttackTakenHitMult"),
        out.stat("ChaosAttackTakenHitMult")
    );
    let cold = out.stat("ColdResist");
    let pen = out.stat("ColdEnemyPen");
    assert_close(
        out.stat("ColdResistTakenHitMulti"),
        1.0 - (cold - pen) / 100.0,
    );
    assert_close(
        out.stat("ColdBaseTakenHitMult"),
        out.stat("ColdResistTakenHitMulti") * 1.1,
    );
    assert_eq!(out.stat("PhysicalEnemyPen"), 0.0);
    assert_eq!(out.stat("PhysicalResist"), 0.0);
    assert_eq!(out.stat("PhysicaltakenFlat"), 0.0);
    Ok(())
}

#[test]
fn mind_over_matter_and_bypass_shape_the_pools() -> TestResult {
    let out = eval_lines(&[
        "+34 to maximum Life",
        "+100 to maximum Mana",
        "30% of Damage is taken from Mana before Life",
    ])?;
    assert_eq!(out.stat("sharedMindOverMatter"), 30.0);
    assert_eq!(out.stat("PhysicalMindOverMatter"), 0.0);
    // Chaos bypasses energy shield, so its pool is computed separately.
    assert_eq!(out.flags.get("AnySpecificMindOverMatter"), Some(&true));
    assert!(out.stat("sharedManaEffectiveLife") > out.stat("Life"));
    assert_eq!(
        out.stat("sharedManaEffectiveLife"),
        out.stat("FireManaEffectiveLife")
    );
    assert_eq!(out.stat("FireTotalPool"), out.stat("FireManaEffectiveLife"));
    assert_eq!(out.stat("ChaosEnergyShieldBypass"), 100.0);
    assert_eq!(out.stat("FireEnergyShieldBypass"), 0.0);
    assert_eq!(out.stat("MinimumBypass"), 0.0);
    assert_close(
        out.stat("FireDotEHP"),
        out.stat("FireTotalPool") / out.stat("FireTakenDotMult"),
    );
    Ok(())
}

#[test]
fn stun_and_ally_keys_use_upstream_defaults() -> TestResult {
    let out = eval_lines(&["+34 to maximum Life"])?;
    assert_eq!(out.stat("StunThreshold"), out.stat("Life"));
    assert_eq!(out.stat("StunAvoidChance"), 0.0);
    assert_close(out.stat("StunDuration"), 11.0 / (1000.0 / 33.0));
    assert_eq!(out.stat("MinionAllyDamageMitigation"), 0.0);
    assert_eq!(out.stat("FrostShieldLife"), 0.0);
    assert_eq!(out.flags.get("AnyAegis"), Some(&false));
    assert_eq!(out.flags.get("AnyGuard"), Some(&false));
    assert_eq!(out.stat("totalTakenDamage"), out.stat("totalEnemyDamage"));
    assert_eq!(out.stat("PhysicalTotalPool"), out.stat("Life"));
    Ok(())
}

#[test]
fn leech_that_persists_at_full_life_counts_as_leeching() -> TestResult {
    const REDUCED: &str = "10% reduced Damage taken while Leeching";
    const PERSISTS: &str = "Life Leech effects are not removed at Full Life";
    let idle = eval_lines(&[REDUCED])?.stat("AttackTakenHitMult");
    let leeching = eval_lines(&[REDUCED, PERSISTS])?.stat("AttackTakenHitMult");
    assert_close(idle, 1.0);
    assert_close(leeching, 0.9);
    Ok(())
}

#[test]
fn enemy_crit_chance_follows_increases_and_never_crit() -> TestResult {
    let enemy_crits = |lines: &'static [&'static str]| {
        let node = Node(2, "Test", "notable", lines);
        run_with_constants(
            &Spec {
                nodes: &[node.0],
                config: &[r#"<Input name="enemyCritChance" number="5"/>"#],
                ..Spec::default()
            },
            &[START_NODE, node],
        )
    };
    let base = enemy_crits(&[])?.stat("EnemyCritChance");
    assert!(base > 0.0);
    let raised = enemy_crits(&["Hits have 100% increased Critical Strike Chance against you"])?;
    assert_close(raised.stat("EnemyCritChance"), base * 2.0);
    let never = enemy_crits(&["Nearby Enemies cannot deal Critical Strikes"])?;
    assert_close(never.stat("EnemyCritChance"), 0.0);
    assert_close(never.stat("EnemyCritEffect"), 1.0);
    Ok(())
}
