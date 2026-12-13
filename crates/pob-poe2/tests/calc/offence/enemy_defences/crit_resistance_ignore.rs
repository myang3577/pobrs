//! Hits that ignore the resistance of the enemy. `IgnoreNonNegativeEleRes` on critical hits: only
//! critical strikes ignore a positive resistance.

use serde_json::json;

use crate::common::builders::num;
use crate::common::{eval_simple, fire_spell, gem_slot};
use pob_poe2::calc::CalcOutput;

const IGNORE_LINE: &str = "Critical Hits ignore non-negative Enemy Monster Elemental Resistances";

fn bolt(fire_resist: i32, lines: &str) -> Result<CalcOutput, String> {
    let config = format!(
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="{fire_resist}"/><Input name="customMods" string="{lines}"/>"#
    );
    eval_simple(
        &json!([fire_spell("Bolt", 100.0, 100.0)]),
        &gem_slot("Bolt", false),
        &config,
    )
}

/// Resistance multipliers of normal and critical hits, from the stored and mitigated averages.
fn hit_mults(out: &CalcOutput) -> Result<(f64, f64), String> {
    let normal = num(out, "FireHitAverage")? / num(out, "FireStoredHitAvg")?;
    let crit = num(out, "FireCritAverage")? / num(out, "FireStoredCritAvg")?;
    Ok((normal, crit))
}

#[test]
fn critical_hits_ignore_a_positive_resistance_but_normal_hits_keep_it() -> Result<(), String> {
    let (normal, crit) = hit_mults(&bolt(50, IGNORE_LINE)?)?;
    assert!((normal - 0.5).abs() < 1e-9, "normal_mult={normal}");
    assert!((crit - 1.0).abs() < 1e-9, "crit_mult={crit}");
    let (plain_normal, plain_crit) = hit_mults(&bolt(50, "")?)?;
    assert!((plain_normal - 0.5).abs() < 1e-9, "{plain_normal}");
    assert!((plain_crit - 0.5).abs() < 1e-9, "{plain_crit}");
    Ok(())
}

#[test]
fn critical_hits_keep_a_negative_resistance() -> Result<(), String> {
    let (normal, crit) = hit_mults(&bolt(-30, IGNORE_LINE)?)?;
    assert!((normal - 1.3).abs() < 1e-9, "normal_mult={normal}");
    assert!((crit - 1.3).abs() < 1e-9, "crit_mult={crit}");
    Ok(())
}

/// Resistance multiplier of fire hits with the skill flags `flags`.
fn mult_with_flags(fire_resist: i32, flags: &[&str]) -> Result<f64, String> {
    let mut skill = fire_spell("Bolt", 100.0, 100.0);
    let mods: Vec<_> = flags
        .iter()
        .map(|name| {
            json!({ "name": name, "mod_type": "FLAG", "value": true, "flags": 0,
                    "keyword_flags": 0, "tags": [] })
        })
        .collect();
    skill["stat_sets"][0]["base_mods"] = json!(mods);
    let config = format!(r#"<Input name="enemyFireResist" number="{fire_resist}"/>"#);
    let out = eval_simple(&json!([skill]), &gem_slot("Bolt", false), &config)?;
    Ok(hit_mults(&out)?.0)
}

#[test]
fn hits_can_ignore_the_resistance_to_a_damage_type() -> Result<(), String> {
    for flag in ["IgnoreFireResistance", "IgnoreElementalResistances"] {
        for resist in [50, -30] {
            let mult = mult_with_flags(resist, &[flag])?;
            assert!((mult - 1.0).abs() < 1e-9, "{flag} {resist}: {mult}");
        }
    }
    let other = mult_with_flags(50, &["IgnoreColdResistance"])?;
    assert!((other - 0.5).abs() < 1e-9, "{other}");
    // Damage that cannot ignore elemental resistances keeps them.
    let kept = mult_with_flags(50, &["IgnoreFireResistance", "CannotElePenIgnore"])?;
    assert!((kept - 0.5).abs() < 1e-9, "{kept}");
    Ok(())
}
