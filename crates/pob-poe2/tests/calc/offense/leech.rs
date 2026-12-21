//! Life, mana, and energy shield leech (`TestLeech_spec.lua` upstream).

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::{
    DUAL_MACE_ITEMS, eval_fixture, mapped_skill, num, tree_and_constants, weapon_base,
};
use crate::common::{eval_simple, fire_spell, gem_slot, map_entry, skill_def};

type TestResult = Result<(), String>;

/// Enemies without resistance, so that a hit deals its rolled fire damage.
const ENEMY: &str =
    r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>"#;
const FIRE_LEECH: &str = "Leech 5% of Fire Damage as Life";

fn close(out: &CalcOutput, name: &str, expected: f64) -> TestResult {
    let actual = num(out, name)?;
    if (actual - expected).abs() < 1e-6 * expected.abs().max(1.0) {
        Ok(())
    } else {
        Err(format!("{name}: want {expected}, got {actual}"))
    }
}

fn config(lines: &[&str], extra: &str) -> String {
    format!(
        r#"{ENEMY}{extra}<Input name="customMods" string="{}"/>"#,
        lines.join("&#10;")
    )
}

/// A spell with one cast per second that deals fire damage between `damage.0` and `damage.1`.
fn bolt(damage: (f64, f64), lines: &[&str], extra: &str) -> Result<CalcOutput, String> {
    eval_simple(
        &json!([fire_spell("FireBolt", damage.0, damage.1)]),
        &gem_slot("FireBolt", false),
        &config(lines, extra),
    )
}

fn plain_bolt(lines: &[&str]) -> Result<CalcOutput, String> {
    bolt((100.0, 100.0), lines, "")
}

/// Dual-wield attack with two fire maces: `(damage range, attacks per second)` per hand.
fn dual_wield(
    hands: [((f64, f64), f64); 2],
    skill_flag: Option<&str>,
    lines: &[&str],
) -> Result<CalcOutput, String> {
    let (tree, mut constants) = tree_and_constants(&[])?;
    let mut stats = json!([]);
    if let Some(flag) = skill_flag {
        let entry = map_entry("SkillData", "LIST", Some(flag), 0);
        constants.skill_stat_map.insert(
            "dual_mode".to_owned(),
            serde_json::from_value(entry).map_err(|e| e.to_string())?,
        );
        stats = json!([{ "key": "dual_mode", "value": 1.0 }]);
    }
    let attack = mapped_skill(
        "DualAtk",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &stats,
        &json!({}),
    );
    let bases: Vec<Value> = ["Slow Mace", "Fast Mace"]
        .iter()
        .zip(hands)
        .map(|(name, ((min, max), rate))| {
            let mut base = weapon_base(name, "One Hand Mace", 0.0, 0.0, rate, None);
            base["weapon"]["fire_min"] = json!(min);
            base["weapon"]["fire_max"] = json!(max);
            base
        })
        .collect();
    let mut all = vec!["Your hits can't be Evaded"];
    all.extend(lines);
    eval_fixture(
        &tree,
        &constants,
        (&json!([]), &json!(bases), &json!([attack])),
        DUAL_MACE_ITEMS,
        &gem_slot("DualAtk", false),
        &config(&all, ""),
    )
}

#[test]
fn spell_leech_recovers_each_resource_over_one_second() -> TestResult {
    let out = plain_bolt(&[
        FIRE_LEECH,
        "Leech 4% of Fire Damage as Mana",
        "Leech 3% of Fire Damage as Energy Shield",
    ])?;
    let uptime = num(&out, "Speed")?.min(1.0);
    for (resource, amount) in [("Life", 5.0), ("Mana", 4.0), ("EnergyShield", 3.0)] {
        close(&out, &format!("{resource}LeechDuration"), 1.0)?;
        close(&out, &format!("{resource}LeechAmountTotal"), amount)?;
        close(&out, &format!("{resource}LeechRateTotal"), amount * uptime)?;
        close(&out, &format!("{resource}LeechGainRate"), amount * uptime)?;
    }
    close(&out, "LifeLeechFromFire", 5.0)?;
    close(&out, "LifeLeechFromCold", 0.0)
}

#[test]
fn weapon_leech_wording_does_not_apply_to_spells() -> TestResult {
    let out = plain_bolt(&["Leeches 5% of Fire Damage as Life"])?;
    close(&out, "LifeLeechRateTotal", 0.0)
}

#[test]
fn per_type_outputs_give_the_mitigated_range() -> TestResult {
    let out = bolt(
        (100.0, 200.0),
        &[],
        r#"<Input name="enemyFireResist" number="50"/>"#,
    )?;
    for (name, value) in [
        ("FireEffMult", 0.5),
        ("FireMin", 50.0),
        ("FireMax", 100.0),
        ("FireHitAverage", 75.0),
        ("ColdMax", 0.0),
    ] {
        close(&out, name, value)?;
    }
    assert!(out.number("ColdEffMult").is_none());
    Ok(())
}

#[test]
fn enemy_leech_resistance_reduces_leech_but_not_gain_on_hit() -> TestResult {
    let (tree, mut constants) = tree_and_constants(&[])?;
    constants.monster_tables.leech_resistance = vec![0.0, 9000.0].try_into()?;
    let eval = |level: u32| {
        eval_fixture(
            &tree,
            &constants,
            (
                &json!([]),
                &json!([]),
                &json!([fire_spell("FireBolt", 100.0, 100.0)]),
            ),
            "",
            &gem_slot("FireBolt", false),
            &config(
                &[FIRE_LEECH, "Gain 10 Life per Enemy Hit"],
                &format!(r#"<Input name="enemyLevel" number="{level}"/>"#),
            ),
        )
    };
    let (low, high) = (eval(1)?, eval(2)?);
    close(&low, "LifeLeechAmountTotal", 5.0)?;
    close(&high, "LifeLeechAmountTotal", 0.5)?;
    close(&high, "LifeOnHit", num(&low, "LifeOnHit")?)?;
    close(
        &high,
        "LifeLeechGainRate",
        num(&high, "LifeLeechRateTotal")? + num(&high, "LifeOnHitRate")?,
    )
}

#[test]
fn leech_amount_and_speed_modifiers_scale_leech() -> TestResult {
    let out = plain_bolt(&[
        FIRE_LEECH,
        "Leech 5% of Fire Damage as Mana",
        "Leech 5% of Fire Damage as Energy Shield",
        "50% increased amount of Life Leeched",
        "20% more amount of Life Leeched",
        "30% increased amount of Energy Shield Leeched",
        "Leech Life 25% faster",
        "Leech Mana 50% slower",
        "Leech Energy Shield 25% faster",
        "Leech Energy Shield 20% more quickly",
    ])?;
    close(&out, "LifeLeechAmountTotal", 9.0)?;
    close(&out, "ManaLeechAmountTotal", 5.0)?;
    close(&out, "EnergyShieldLeechAmountTotal", 6.5)?;
    close(&out, "LifeLeechDuration", 0.8)?;
    close(&out, "ManaLeechDuration", 2.0)?;
    close(&out, "EnergyShieldLeechDuration", 1.0 / 1.5)?;
    let slow = plain_bolt(&[FIRE_LEECH, "Leech Life 150% slower"])?;
    close(&slow, "LifeLeechDuration", 100.0)?;
    close(&slow, "LifeLeechRateOverTime", 0.05)
}

#[test]
fn recovery_rate_scales_only_leech_over_time() -> TestResult {
    let lines = [FIRE_LEECH, "20% of Life Leech is Instant"];
    let base = plain_bolt(&lines)?;
    let out = plain_bolt(&[lines[0], lines[1], "50% increased Life Recovery Rate"])?;
    for name in ["LifeLeechAmountTotal", "LifeLeechRateInstant"] {
        close(&out, name, num(&base, name)?)?;
    }
    let rate = num(&base, "LifeLeechRateOverTime")?;
    assert!(rate > 0.0);
    close(&out, "LifeLeechRateOverTime", rate * 1.5)
}

#[test]
fn leech_uses_at_most_the_damage_cap_of_a_hit() -> TestResult {
    let capped = bolt((50_000.0, 50_000.0), &[FIRE_LEECH], "")?;
    close(&capped, "LifeLeechAmountTotal", 2000.0)?;
    // The cap applies to the whole hit, so damage that does not leech takes a share of it.
    let mixed = bolt(
        (50_000.0, 50_000.0),
        &[FIRE_LEECH, "Gain 100% of Fire Damage as Extra Cold Damage"],
        r#"<Input name="enemyColdResist" number="0"/>"#,
    )?;
    close(&mixed, "LifeLeechAmountTotal", 1000.0)
}

#[test]
fn instant_leech_uses_the_average_hit() -> TestResult {
    let partial = bolt(
        (100.0, 300.0),
        &[
            FIRE_LEECH,
            "20% of Life Leech is Instant",
            "300% increased Cast Speed",
        ],
        "",
    )?;
    let instances = num(&partial, "LifeLeechInstances")?;
    assert!(instances > 2.0, "{instances}");
    let strongest = (100.0 + instances / (instances + 1.0) * 200.0) * 0.05;
    close(&partial, "LifeLeechBaseEffective", strongest)?;
    close(&partial, "LifeLeechAmountInstant", 2.0)?;
    close(&partial, "LifeLeechRateOverTime", strongest * 0.8)?;
    close(
        &partial,
        "LifeLeechRateInstant",
        2.0 * num(&partial, "Speed")?,
    )?;
    let full = plain_bolt(&[
        FIRE_LEECH,
        "Life Leech is Instant",
        "50% of Life Leech is Instant",
    ])?;
    close(&full, "LifeLeechInstantProportion", 1.0)?;
    close(&full, "LifeLeechDuration", 0.0)?;
    close(&full, "LifeLeechInstances", 0.0)?;
    close(&full, "LifeLeechBaseEffective", 5.0)?;
    close(&full, "LifeLeechRateOverTime", 0.0)?;
    close(&full, "LifeLeechRateTotal", 5.0 * num(&full, "Speed")?)
}

#[test]
fn unaffected_by_non_instant_life_leech_keeps_instant_leech() -> TestResult {
    let out = plain_bolt(&[
        FIRE_LEECH,
        "20% of Life Leech is Instant",
        "Life recovery from non-instant leech is not applied",
    ])?;
    close(&out, "LifeLeechRateOverTime", 0.0)?;
    close(&out, "LifeLeechAmountTotal", 1.0)?;
    close(
        &out,
        "LifeLeechRateTotal",
        num(&out, "LifeLeechRateInstant")?,
    )
}

#[test]
fn life_leech_moves_to_energy_shield() -> TestResult {
    let ghost = plain_bolt(&[FIRE_LEECH, "Life Leech is Converted to Energy Shield Leech"])?;
    close(&ghost, "LifeLeechFromFire", 0.0)?;
    close(&ghost, "EnergyShieldLeechFromFire", 5.0)?;
    close(&ghost, "LifeLeechRateTotal", 0.0)?;
    close(&ghost, "EnergyShieldLeechAmountTotal", 5.0)?;
    let ambition = bolt(
        (100.0, 100.0),
        &[
            FIRE_LEECH,
            "Life Leech effects recover Energy Shield instead while on Full Life",
        ],
        r#"<Input name="conditionFullLife" boolean="true"/><Input name="conditionLeechingLife" boolean="true"/>"#,
    )?;
    close(&ambition, "LifeLeechAmountTotal", 0.0)?;
    close(&ambition, "EnergyShieldLeechAmountTotal", 5.0)
}

#[test]
fn mana_instant_leech_applies_to_energy_shield() -> TestResult {
    let out = plain_bolt(&[
        "Leech 5% of Fire Damage as Energy Shield",
        "25% of Mana Leech is Instant",
        "Mana Leech effects also recover Energy Shield",
    ])?;
    close(&out, "EnergyShieldLeechInstantProportion", 0.25)?;
    close(&out, "EnergyShieldLeechAmountInstant", 1.25)
}

#[test]
fn leech_can_use_other_damage_types_than_physical() -> TestResult {
    let physical = "Leech 5% of Physical Damage as Life";
    let also = plain_bolt(&[
        physical,
        "Life Leech recovers based on Elemental damage as well as Physical damage",
    ])?;
    close(&also, "LifeLeechFromPhysical", 5.0)?;
    close(&also, "LifeLeechFromFire", 5.0)?;
    let instead = plain_bolt(&[
        physical,
        "Life Leech recovers based on Elemental damage instead of Physical damage",
    ])?;
    close(&instead, "LifeLeechFromPhysical", 0.0)?;
    close(&instead, "LifeLeechFromFire", 5.0)
}

#[test]
fn cannot_leech_and_cannot_gain_block_one_resource() -> TestResult {
    for blocked in ["Cannot Leech Life", "Cannot Gain Life"] {
        let out = plain_bolt(&[FIRE_LEECH, "Leech 5% of Fire Damage as Mana", blocked])?;
        close(&out, "LifeLeechRateTotal", 0.0)?;
        close(&out, "ManaLeechAmountTotal", 5.0)?;
    }
    Ok(())
}

#[test]
fn totems_leech_only_to_the_player() -> TestResult {
    let totem = skill_def(
        "Totem",
        Some(1.0),
        &["Spell", "Damage", "Fire", "SummonsTotem"],
        &["spell", "hit", "totem"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
    );
    let eval = |lines: &[&str]| {
        eval_simple(
            &json!([totem]),
            &gem_slot("Totem", false),
            &config(lines, ""),
        )
    };
    let own = eval(&[FIRE_LEECH, "Gain 10 Life per Enemy Hit"])?;
    close(&own, "LifeLeechRateTotal", 0.0)?;
    close(&own, "LifeOnHit", 0.0)?;
    let player = eval(&["3% of damage dealt by your Totems is Leeched to you as Life"])?;
    close(&player, "LifeLeechFromFire", 3.0)?;
    close(&player, "LifeLeechAmountTotal", 3.0)
}

#[test]
fn alternating_weapons_use_the_strongest_overlapping_hand() -> TestResult {
    let hands = |rate: f64| [((100.0, 100.0), rate), ((50.0, 50.0), rate)];
    let fast = dual_wield(hands(3.0), None, &[FIRE_LEECH])?;
    close(&fast, "LifeLeechInstances", num(&fast, "Speed")?)?;
    close(&fast, "LifeLeechAmountTotal", 5.0)?;
    let slow = dual_wield(hands(0.4), None, &[FIRE_LEECH])?;
    let instances = num(&slow, "LifeLeechInstances")?;
    assert!(instances < 1.0, "{instances}");
    close(&slow, "LifeLeechAmountTotal", 3.75)?;
    close(&slow, "LifeLeechRateOverTime", 3.75 * instances)
}

#[test]
fn simultaneous_weapons_pool_their_rolls() -> TestResult {
    let wide = ((100.0, 300.0), 3.0);
    let out = dual_wield(
        [wide, wide],
        Some("doubleHitsWhenDualWielding"),
        &[FIRE_LEECH],
    )?;
    let instances = 2.0 * num(&out, "LifeLeechInstances")?;
    let pooled = (100.0 + instances / (instances + 1.0) * 200.0) * 0.05;
    close(&out, "LifeLeechAmountTotal", pooled)
}

#[test]
fn combined_weapon_hits_share_one_damage_cap() -> TestResult {
    let eval = |damage: f64| {
        dual_wield(
            [((damage, damage), 3.0), ((damage, damage), 3.0)],
            Some("combinesHitsWhenDualWielding"),
            &[FIRE_LEECH, "20% of Life Leech is Instant"],
        )
    };
    let below = eval(1000.0)?;
    close(&below, "LifeLeechAmountTotal", 100.0)?;
    let above = eval(30_000.0)?;
    close(&above, "LifeLeechAmountTotal", 2000.0)?;
    close(&above, "LifeLeechAmountInstant", 400.0)
}

#[test]
fn fake_hit_disables_leech_and_gain_on_hit() -> TestResult {
    let mut skill = fire_spell("FakeHitBolt", 200.0, 200.0);
    skill["stat_sets"][0]["base_flags"] = json!(["spell", "hit", "fakeHit"]);
    let out = eval_simple(
        &json!([skill]),
        &gem_slot("FakeHitBolt", false),
        &config(
            &[
                FIRE_LEECH,
                "Leech 5% of Fire Damage as Mana",
                "Leech 5% of Fire Damage as Energy Shield",
                "Gain 10 Life per Enemy Hit",
            ],
            "",
        ),
    )?;
    for stat in [
        "LifeLeechRateTotal",
        "LifeLeechAmountTotal",
        "ManaLeechRateTotal",
        "EnergyShieldLeechRateTotal",
        "LifeOnHit",
    ] {
        close(&out, stat, 0.0)?;
    }
    Ok(())
}

#[test]
fn show_average_models_single_use_across_rate_recovery_and_dual_wield() -> TestResult {
    let mut skill = fire_spell("AvgBolt", 100.0, 500.0);
    skill["stat_sets"][0]["base_mods"] = json!([crate::active_skills::skill_data(
        "showAverage",
        &json!(true)
    )]);
    let eval = |lines: &[&str]| {
        eval_simple(
            &json!([skill]),
            &gem_slot("AvgBolt", false),
            &config(lines, ""),
        )
    };
    // High cast speed must still use 1 instance (50% roll -> avg 300 * 5% = 15).
    let base = eval(&[FIRE_LEECH, "200% increased Cast Speed"])?;
    close(&base, "LifeLeechInstances", 1.0)?;
    close(&base, "LifeLeechAmountTotal", 15.0)?;
    close(&base, "LifeLeechRateTotal", 15.0)?;
    close(&base, "LifeLeechAmountPerHit", 15.0)?;

    // Faster leech halves duration and doubles over-time rate while keeping amount and per-hit.
    let fast = eval(&[FIRE_LEECH, "Leech Life 100% faster"])?;
    close(&fast, "LifeLeechDuration", 0.5)?;
    close(&fast, "LifeLeechAmountTotal", 15.0)?;
    close(&fast, "LifeLeechRateTotal", 30.0)?;
    close(&fast, "LifeLeechAmountPerHit", 15.0)?;

    // Recovery rate scales both over-time rate and per-hit recovery.
    let rec = eval(&[FIRE_LEECH, "50% increased Life Recovery Rate"])?;
    close(&rec, "LifeLeechRateTotal", 22.5)?;
    close(&rec, "LifeLeechAmountPerHit", 22.5)?;

    // Dual-wield alternating with showAverage averages MH and OH (50/50), even at high speed.
    let (tree, constants) = tree_and_constants(&[])?;
    let mut atk = mapped_skill(
        "DualAvg",
        None,
        &["Attack", "Melee"],
        &["attack", "hit", "melee"],
        &json!([]),
        &json!({}),
    );
    atk["stat_sets"][0]["base_mods"] = json!([crate::active_skills::skill_data(
        "showAverage",
        &json!(true)
    )]);
    let mut bases = Vec::new();
    for (name, dmg) in [("Slow Mace", 500.0), ("Fast Mace", 100.0)] {
        let mut base = weapon_base(name, "One Hand Mace", 0.0, 0.0, 3.0, None);
        base["weapon"]["fire_min"] = json!(dmg);
        base["weapon"]["fire_max"] = json!(dmg);
        bases.push(base);
    }
    let alt = eval_fixture(
        &tree,
        &constants,
        (&json!([]), &json!(bases), &json!([atk.clone()])),
        DUAL_MACE_ITEMS,
        &gem_slot("DualAvg", false),
        &config(&["Your hits can't be Evaded", FIRE_LEECH], ""),
    )?;
    // MH 25, OH 5 -> 50/50 average = 15.
    close(&alt, "LifeLeechAmountTotal", 15.0)?;
    close(&alt, "LifeLeechRateTotal", 15.0)?;

    // Dual-wield doubleHitsWhenDualWielding with partial instant leech sums instant from both
    // hands and sets instant rate to 0.
    atk["stat_sets"][0]["base_mods"] = json!([
        crate::active_skills::skill_data("showAverage", &json!(true)),
        crate::active_skills::skill_data("doubleHitsWhenDualWielding", &json!(true)),
    ]);
    let dw = eval_fixture(
        &tree,
        &constants,
        (&json!([]), &json!(bases), &json!([atk])),
        DUAL_MACE_ITEMS,
        &gem_slot("DualAvg", false),
        &config(
            &[
                "Your hits can't be Evaded",
                FIRE_LEECH,
                "20% of Life Leech is Instant",
                "Gain 10 Life per Enemy Hit with Attacks",
            ],
            "",
        ),
    )?;
    // Instant: (25 + 5) * 0.2 = 6; over-time: max(25, 5) * 0.8 = 20 -> total 26.
    close(&dw, "LifeLeechAmountInstant", 6.0)?;
    close(&dw, "LifeLeechRateInstant", 0.0)?;
    close(&dw, "LifeLeechRateOverTime", 20.0)?;
    close(&dw, "LifeLeechRateTotal", 20.0)?;
    close(&dw, "LifeLeechAmountTotal", 26.0)?;
    close(&dw, "LifeLeechAmountPerHit", 26.0)?;
    close(&dw, "LifeLeechGainPerHit", 36.0)
}
