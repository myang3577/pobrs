//! Recovery, recoup, threshold, charge, and cost outputs.

use crate::breakdown::{TestResult, data_with_skill, set_skill};
use crate::common::builders::sorceress_class;
use crate::common::{eval_simple, fire_spell, gem_slot, global_mod_skill};
use crate::parse_mod;
use pob_core::CalcRequest;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModTag, ModValue};
use pob_data_gen::{game_data::GameDataBundle, tree::PassiveTreeData};
use pob_poe2::calc::{CalcOutput, Poe2GameData, calculate_request};
use serde_json::{Value, json};

/// Runs a one-node Sorceress build with `config` inputs and `items` XML.
fn run(items: &str, config: &str) -> Result<CalcOutput, String> {
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "mastery_effects": {},
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
        "nodes": [{ "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "R", "kind": "normal", "stats": [], "in_edges": [],
            "out_edges": [], "grant_passive_points": 0 }],
        "classes": [sorceress_class()]
    }))
    .map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "t", "bases": [], "gems": [], "skills": []
    })))
    .map_err(|e| e.to_string())?;
    let constants = crate::constants()?;
    let parts = [
        r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>"#,
        r#"<Tree activeSpec="1"><Spec classId="7" nodes="1"/></Tree>"#,
        &format!(r#"<Items activeItemSet="1">{items}</Items>"#),
        &format!(r#"<Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config>"#),
        "</PathOfBuilding2>",
    ];
    let xml = parts.concat();
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    crate::common::calc_output(&doc, &tree, &data, &constants)
}

fn custom(lines: &str) -> String {
    format!(r#"<Input name="customMods" string="{lines}"/>"#)
}

fn num(out: &CalcOutput, name: &str) -> Result<f64, String> {
    out.number(name).ok_or_else(|| format!("missing {name}"))
}

#[test]
fn unlucky_worst_of_snaps_to_allowed_values() -> Result<(), String> {
    let block = |worst_of: f64| -> Result<f64, String> {
        let config = format!(
            r#"<Input name="EHPUnluckyWorstOf" number="{worst_of}"/>{}"#,
            custom("+40% to Block chance&#10;Chance to Block is Lucky")
        );
        num(&run("", &config)?, "EffectiveBlockChance")
    };
    // Before the fix, 3 never ended the loop.
    assert!((block(3.0)? - block(2.0)?).abs() < 1e-9);
    assert!((block(7.0)? - block(4.0)?).abs() < 1e-9);
    Ok(())
}

#[test]
fn generic_while_affected_by_is_not_an_affected_by_condition() {
    for line in [
        "10% increased Damage while affected by elemental ailments",
        "10% increased Damage while affected by an ailment",
    ] {
        let result = parse_mod(line);
        let conditioned = result.mods.iter().any(|m| {
            m.tags.iter().any(
                |t| matches!(t, ModTag::Condition { var, .. } if var.starts_with("AffectedBy")),
            )
        });
        assert!(!conditioned, "line: {line}");
    }
}

#[test]
fn parser_reads_the_real_build_gaps() {
    let names = |line: &str| -> Vec<(String, f64)> {
        let result = parse_mod(line);
        assert_eq!(result.unparsed_remainder, None, "line: {line}");
        result
            .mods
            .iter()
            .map(|m| {
                (
                    m.name.clone(),
                    match m.value {
                        ModValue::Number(n) => n,
                        _ => f64::NAN,
                    },
                )
            })
            .collect()
    };
    let ok = |line: &str, name: &str, value: f64| {
        assert_eq!(names(line), vec![(name.to_owned(), value)], "line: {line}");
    };
    ok(
        "Gain 20% of Damage as Extra Cold Damage",
        "DamageGainAsCold",
        20.0,
    );
    ok(
        "Gain 10% of Physical Damage as Extra Fire Damage",
        "PhysicalDamageGainAsFire",
        10.0,
    );
    ok(
        "Gain 5% of Elemental Damage as Extra Chaos Damage",
        "ElementalDamageGainAsChaos",
        5.0,
    );
    ok(
        "Gain additional Ailment Threshold equal to 15% of maximum Energy Shield",
        "AilmentThreshold",
        1.0,
    );
    ok(
        "Gain additional Stun Threshold equal to 10% of maximum Energy Shield",
        "StunThreshold",
        1.0,
    );
    ok(
        "+30% of Armour also applies to Cold Damage",
        "ArmourAppliesToColdDamageTaken",
        30.0,
    );
    ok(
        "+15% of Armour also applies to Fire Damage",
        "ArmourAppliesToFireDamageTaken",
        15.0,
    );
    ok(
        "+1 to Spirit for every 8 Item Energy Shield on Equipped Body Armour",
        "Spirit",
        1.0,
    );
    ok(
        "Aura Skills have 20% increased Magnitudes",
        "Magnitude",
        20.0,
    );
    ok(
        "12% increased Life Recovery from Flasks",
        "FlaskLifeRecovery",
        12.0,
    );
}

#[test]
fn thresholds_use_life_and_maximum_energy_shield() -> Result<(), String> {
    let out = run(
        "",
        &custom(
            "+1000 to maximum Energy Shield&#10;Gain additional Ailment Threshold equal to 10% of maximum Energy Shield&#10;Gain additional Stun Threshold equal to 20% of maximum Energy Shield",
        ),
    )?;
    let life = num(&out, "Life")?;
    let es = num(&out, "EnergyShield")?;
    assert!(es >= 1000.0);
    // Base 50% of life (`CalcSetup.lua:73`), plus the percentage of energy shield.
    assert_eq!(
        num(&out, "AilmentThreshold")?,
        (life * 0.5).ceil() + (es * 0.1).ceil()
    );
    assert_eq!(num(&out, "StunThreshold")?, life + (es * 0.2).ceil());
    Ok(())
}

#[test]
fn charge_outputs_follow_upstream_defaults() -> Result<(), String> {
    let out = run("", "")?;
    for (name, value) in [
        ("PowerChargesMax", 3.0),
        ("PowerChargesMin", 0.0),
        ("PowerCharges", 0.0),
        ("FrenzyChargesMax", 3.0),
        ("EnduranceChargesMax", 3.0),
        ("PowerChargesDuration", 15.0),
        ("BloodChargesMax", 5.0),
        ("BloodCharges", 5.0),
        ("InspirationChargesMax", 5.0),
        ("InspirationCharges", 5.0),
        ("TotalCharges", 0.0),
        ("RemovableTotalCharges", 0.0),
        ("SiphoningChargesMax", 0.0),
        ("AbsorptionChargesMax", 0.0),
    ] {
        assert_eq!(num(&out, name)?, value, "{name}");
    }
    let used = run("", r#"<Input name="usePowerCharges" boolean="true"/>"#)?;
    assert_eq!(num(&used, "PowerCharges")?, 3.0);
    assert_eq!(num(&used, "RemovablePowerCharges")?, 3.0);
    assert_eq!(num(&used, "TotalCharges")?, 3.0);
    Ok(())
}

#[test]
fn damage_reduction_and_avoidance_outputs() -> Result<(), String> {
    let out = run(
        "",
        &custom("+20% chance to Avoid Bleeding&#10;5% additional Physical Damage Reduction"),
    )?;
    assert_eq!(num(&out, "DamageReductionMax")?, 90.0);
    assert_eq!(num(&out, "FireDamageReductionMax")?, 90.0);
    assert_eq!(num(&out, "BaseFireDamageReduction")?, 0.0);
    assert_eq!(num(&out, "BasePhysicalDamageReduction")?, 5.0);
    assert_eq!(num(&out, "BasePhysicalDamageReductionWhenHit")?, 5.0);
    assert_eq!(num(&out, "AvoidFireDamageChance")?, 0.0);
    assert_eq!(num(&out, "StunAvoidChance")?, 0.0);
    assert!(num(&out, "BleedAvoidChance")? >= 0.0);
    Ok(())
}

#[test]
fn full_conversion_keeps_the_exact_part_max_hit() -> Result<(), String> {
    let out = run(
        "",
        &custom("100% of Physical Damage from Hits taken as Fire Damage"),
    )?;
    let pool = num(&out, "FireTotalHitPool")?;
    // A full conversion needs no smoothing.
    assert_eq!(
        num(&out, "PhysicalMaximumHitTaken")?,
        (pool / (1.0 - num(&out, "FireResist")? / 100.0)).round()
    );
    Ok(())
}

/// `ShockMinimum` without a `Shocked` enemy adds no damage taken.
#[test]
fn shock_minimum_needs_the_shocked_condition() -> Result<(), String> {
    let slots = format!(
        "{}{}",
        gem_slot("FireBolt", false),
        gem_slot("ShockMinBuff", true)
    );
    let skills = json!([
        fire_spell("FireBolt", 100.0, 100.0),
        global_mod_skill(
            "ShockMinBuff",
            &["Spell"],
            ("shock_min", 30.0),
            ("ShockMinimum", "BASE"),
            ("Buff", "Shock Min"),
        )
    ]);
    let hit = |shocked: bool| -> Result<f64, String> {
        let flag = if shocked {
            r#"<Input name="conditionEnemyShocked" boolean="true"/>"#
        } else {
            ""
        };
        let cfg = format!(
            r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>{flag}"#
        );
        eval_simple(&skills, &slots, &cfg)?
            .number("AverageHit")
            .ok_or_else(|| "no AverageHit".to_owned())
    };
    assert!((hit(false)? - 100.0).abs() < 1e-6);
    assert!(hit(true)? > 100.0);
    Ok(())
}

/// Evaluates a one-node Sorceress build with `lines` as custom modifiers.
fn eval_lines(skills: &Value, skill_block: &str, lines: &[&str]) -> Result<CalcOutput, String> {
    let config = format!(
        r#"<Input name="customMods" string="{}"/>"#,
        lines.join("&#10;")
    );
    eval_simple(skills, skill_block, &config)
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6 * expected.abs().max(1.0),
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn regeneration_and_recovery_rates() -> Result<(), String> {
    let out = eval_lines(
        &json!([]),
        "",
        &[
            "Regenerate 5 Life per second",
            "20% increased Life Regeneration rate",
        ],
    )?;
    let life = num(&out, "Life")?;
    assert_close(num(&out, "LifeRegen")?, 6.0, "LifeRegen");
    assert_close(num(&out, "LifeRegenInc")?, 20.0, "LifeRegenInc");
    assert_close(num(&out, "LifeRegenRecovery")?, 6.0, "LifeRegenRecovery");
    assert_close(
        num(&out, "LifeRegenPercent")?,
        (6.0 / life * 1000.0).round() / 10.0,
        "LifeRegenPercent",
    );
    assert_close(num(&out, "LifeDegen")?, 0.0, "LifeDegen");
    assert_close(
        num(&out, "ManaRecoveryRateMod")?,
        1.0,
        "ManaRecoveryRateMod",
    );
    Ok(())
}

#[test]
fn energy_shield_recharge_delay_and_flags() -> Result<(), String> {
    let out = eval_lines(
        &json!([]),
        "",
        &["25% faster start of Energy Shield Recharge"],
    )?;
    assert_close(num(&out, "EnergyShieldRechargeDelay")?, 4.0 / 1.25, "delay");
    assert_eq!(
        out.flag("EnergyShieldRechargeAppliesToEnergyShield"),
        Some(true)
    );
    // Upstream leaves the life flag unset when it is false.
    assert_eq!(out.flag("EnergyShieldRechargeAppliesToLife"), None);

    let out = eval_lines(&json!([]), "", &["Cannot Recharge Energy Shield"])?;
    assert_eq!(
        out.flag("EnergyShieldRechargeAppliesToEnergyShield"),
        Some(false)
    );
    assert!(out.number("EnergyShieldRechargeDelay").is_none());
    Ok(())
}

#[test]
fn recoup_scales_with_the_recovery_rate() -> Result<(), String> {
    let out = eval_lines(
        &json!([]),
        "",
        &[
            "10% of Damage taken Recouped as Energy Shield",
            "10% of Fire Damage taken Recouped as Life",
            "10% increased Energy Shield Recovery rate",
        ],
    )?;
    assert_close(num(&out, "EnergyShieldRecoveryRateMod")?, 1.1, "rate mod");
    assert_close(num(&out, "EnergyShieldRecoup")?, 11.0, "EnergyShieldRecoup");
    assert_close(num(&out, "FireLifeRecoup")?, 10.0, "FireLifeRecoup");
    assert_close(num(&out, "ColdLifeRecoup")?, 0.0, "ColdLifeRecoup");
    assert_close(num(&out, "anyRecoup")?, 21.0, "anyRecoup");
    Ok(())
}

#[test]
fn taken_hit_matches_taken_damage_times_base_multiplier() -> Result<(), String> {
    let out = eval_lines(
        &json!([]),
        "",
        &[
            "15% increased Damage taken",
            "30% of Fire Damage taken as Cold Damage",
        ],
    )?;
    let mut total = 0.0;
    for kind in ["Physical", "Lightning", "Cold", "Fire", "Chaos"] {
        let damage = num(&out, &format!("{kind}TakenDamage"))?;
        let hit = num(&out, &format!("{kind}TakenHit"))?;
        let base = num(&out, &format!("{kind}BaseTakenHitMult"))?;
        assert_close(hit, damage * base, &format!("{kind}TakenHit"));
        assert_close(
            num(&out, &format!("{kind}AfterReductionTakenHitMulti"))?,
            1.15,
            kind,
        );
        total += hit;
    }
    assert_close(num(&out, "totalTakenHit")?, total, "totalTakenHit");
    assert_close(num(&out, "AttackTakenHitMult")?, 1.15, "AttackTakenHitMult");
    let fire = num(&out, "FireEnemyDamage")?;
    assert_close(num(&out, "FireTakenDamage")?, fire * 0.7, "FireTakenDamage");
    let cold = num(&out, "ColdEnemyDamage")?;
    assert_close(
        num(&out, "ColdTakenDamage")?,
        cold + fire * 0.3,
        "ColdTakenDamage",
    );
    assert_close(
        num(&out, "totalTakenDamage")?,
        num(&out, "totalEnemyDamage")?,
        "total damage is conserved",
    );
    Ok(())
}

#[test]
fn damage_over_time_multiplier_uses_resistance_and_taken_modifiers() -> Result<(), String> {
    let out = eval_lines(&json!([]), "", &["15% increased Damage taken"])?;
    let resist = num(&out, "FireResist")?;
    assert_close(
        num(&out, "FireTakenDotMult")?,
        (1.0 - resist / 100.0) * 1.15,
        "FireTakenDotMult",
    );
    assert_close(
        num(&out, "FireDotEHP")?,
        num(&out, "FireTotalPool")? / num(&out, "FireTakenDotMult")?,
        "FireDotEHP",
    );
    Ok(())
}

#[test]
fn skill_costs_and_cost_per_second() -> Result<(), String> {
    let mut spell = fire_spell("CostSpell", 10.0, 20.0);
    spell["levels"][0]["cost"] = json!({ "Mana": 20.0 });
    let skills = json!([spell]);
    let out = eval_lines(&skills, &gem_slot("CostSpell", false), &[])?;
    assert_eq!(out.flag("ManaHasCost"), Some(true));
    assert_eq!(out.flag("LifeHasCost"), Some(false));
    assert_close(num(&out, "ManaCost")?, 20.0, "ManaCost");
    assert_close(num(&out, "ManaCostRaw")?, 20.0, "ManaCostRaw");
    assert_close(
        num(&out, "ManaPerSecondCost")?,
        20.0 * num(&out, "Speed")?,
        "ManaPerSecondCost",
    );
    assert_eq!(out.flag("ManaPerSecondHasCost"), Some(true));
    assert_close(
        num(&out, "ManaCostPayablePool")?,
        num(&out, "ManaUnreserved")?,
        "pool",
    );
    Ok(())
}

#[test]
fn a_skill_that_costs_more_than_the_pool_is_in_the_list() -> TestResult {
    let tree = crate::tree()?;
    let mut doc = crate::build(1, "1", "", "", "")?;
    set_skill(&mut doc, "CostSpell", false)?;
    for (cost, list) in [(20.0, None), (20_000.0, Some("CostSpell"))] {
        let mut spell = fire_spell("CostSpell", 10.0, 20.0);
        spell["levels"][0]["cost"] = json!({ "Mana": cost });
        let data = data_with_skill(spell)?;
        let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree);
        let game = Poe2GameData {
            tree: &tree,
            data: &data,
            constants: &crate::constants()?,
            parser: &parser,
            conquest_source: None,
        };
        let request = CalcRequest {
            lists: pob_core::CalcLists {
                unpayable_skills: true,
                ..pob_core::CalcLists::default()
            },
            ..CalcRequest::default()
        };
        let out = calculate_request(&doc, &game, &request)
            .map_err(|e| e.to_string())?
            .output;
        assert_eq!(out.text("ManaCostWarningList"), list);
    }
    Ok(())
}

#[test]
fn burst_outputs_default_to_one_hit() -> Result<(), String> {
    let skills = json!([fire_spell("BurstSpell", 10.0, 20.0)]);
    let out = eval_lines(&skills, &gem_slot("BurstSpell", false), &[])?;
    assert_close(num(&out, "AverageBurstHits")?, 1.0, "AverageBurstHits");
    assert_close(
        num(&out, "AverageBurstDamage")?,
        num(&out, "AverageDamage")?,
        "AverageBurstDamage",
    );
    assert_eq!(out.flag("ShowBurst"), Some(false));
    Ok(())
}
