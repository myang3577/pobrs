//! Regression tests for the `rev-phase4-wave5` `PoE` 2 findings, the real-build parser rules, and
//! the charge and defence output blocks.

mod common;

use common::{eval_simple, fire_spell, gem_slot, global_mod_skill};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{ModTag, ModValue};
use pob_data_gen::{
    constants::GameConstantsBundle, game_data::GameDataBundle, tree::PassiveTreeData,
};
use pob_poe2::calc::{CalcOutput, calculate_build_with_constants};
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

/// Runs a one-node Sorceress build with `config` inputs and `items` XML.
fn run(items: &str, config: &str) -> Result<CalcOutput, String> {
    let tree: PassiveTreeData = serde_json::from_value(json!({
        "game": "poe2", "tree_version": "0_5", "upstream_commit": "t", "groups": [],
        "nodes": [{ "id": 1, "name": "R", "kind": "normal", "stats": [], "in_edges": [],
            "out_edges": [], "grant_passive_points": 0 }],
        "classes": [{ "id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [],
            "base_str": 7, "base_dex": 7, "base_int": 15 }]
    }))
    .map_err(|e| e.to_string())?;
    let data: GameDataBundle = serde_json::from_value(json!({
        "game": "poe2", "upstream_commit": "t", "bases": [], "gems": [], "skills": []
    }))
    .map_err(|e| e.to_string())?;
    let constants: GameConstantsBundle = serde_json::from_value(json!({
        "game": "poe2", "upstream_commit": "t", "character_constants": {},
        "game_constants": { "DefaultMaxEvadeChancePercent": 95 }, "monster_constants": {},
        "monster_tables": { "monsterAccuracyTable": vec![8000.0; 100] }, "skill_stat_map": {}
    }))
    .map_err(|e| e.to_string())?;
    let parts = [
        r#"<PathOfBuilding2><Build level="1" className="Sorceress"/>"#,
        r#"<Tree activeSpec="1"><Spec classId="7" nodes="1"/></Tree>"#,
        &format!(r#"<Items activeItemSet="1">{items}</Items>"#),
        &format!(r#"<Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config>"#),
        "</PathOfBuilding2>",
    ];
    let xml = parts.concat();
    let doc = BuildDocument::parse(&xml).map_err(|e| e.to_string())?;
    Ok(calculate_build_with_constants(&doc, &tree, &data, &constants).output)
}

fn custom(lines: &str) -> String {
    format!(r#"<Input name="customMods" string="{lines}"/>"#)
}

fn num(out: &CalcOutput, name: &str) -> Result<f64, String> {
    out.number(name).ok_or_else(|| format!("missing {name}"))
}

#[test]
fn w5_1_unlucky_worst_of_snaps_to_allowed_values() -> Result<(), String> {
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
fn w5_6_generic_while_affected_by_is_not_an_affected_by_condition() {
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
    assert_eq!(num(&out, "BasePhysicalDamageReductionWhenHit")?, 0.0);
    assert_eq!(num(&out, "AvoidFireDamageChance")?, 0.0);
    assert_eq!(num(&out, "StunAvoidChance")?, 0.0);
    assert!(num(&out, "BleedAvoidChance")? >= 0.0);
    Ok(())
}

#[test]
fn w5_4_full_conversion_keeps_the_exact_part_max_hit() -> Result<(), String> {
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
fn w5_2_shock_minimum_needs_the_shocked_condition() -> Result<(), String> {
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
            ("shock_min", 1.0),
            ("ShockMinimum", "BASE", Some(30.0)),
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
