//! Breakdowns of the offense of the main skill in the Calcs tab.

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::{DUAL_MACE_ITEMS, dual_mace_data, mod_json};
use crate::common::{calcs_output, fire_dot_spell, gem_slot, global_mod_skill};

pub(super) fn lines(out: &CalcOutput, name: &str) -> Result<Vec<String>, String> {
    out.breakdowns
        .as_ref()
        .and_then(|b| b.get(name))
        .map(|b| b.lines.clone())
        .ok_or_else(|| format!("no breakdown {name}"))
}

#[test]
fn skill_damage_over_time_shows_its_steps_and_the_resistance_of_the_enemy() -> Result<(), String> {
    let dot = fire_dot_spell("Test", 100.0);
    let config =
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="29"/>"#;
    let out = calcs_output(
        &json!({ "skills": [dot] }),
        "",
        &gem_slot("Test", false),
        config,
    )?;
    // `CalcOffence.lua:6455-6483`.
    assert_eq!(
        lines(&out, "FireDot")?,
        [
            "100.0 ^8(base damage per second)",
            "x 0.710 ^8(effective DPS modifier)",
            "= 71.0 ^8per second",
        ]
    );
    assert_eq!(
        lines(&out, "FireDotEffMult")?,
        [
            "Enemy resistance: 29%",
            "Effective DPS modifier:",
            "x 0.71 ^8(resistance)",
            "= 0.710",
        ]
    );
    Ok(())
}

#[test]
fn aura_effect_and_projectile_speed_show_their_modifiers() -> Result<(), String> {
    let mut aura = global_mod_skill(
        "AuraA",
        &["Spell", "Aura", "Projectile"],
        ("aura_life", 10.0),
        ("Life", "INC"),
        ("Aura", "Aura A"),
    );
    let more = |name: &str| mod_json(name, "MORE", &json!(10.0), &json!([]));
    aura["stat_sets"][0]["base_flags"] = json!(["spell", "projectile"]);
    aura["stat_sets"][0]["base_mods"] = json!([more("AuraEffect"), more("ProjectileSpeed")]);
    let mods = r#"<CustomModifierBlock title="T" enabled="true">20% increased Aura Effect
30% increased Projectile Speed</CustomModifierBlock>"#;
    let out = calcs_output(
        &json!({ "skills": [aura] }),
        "",
        &gem_slot("AuraA", false),
        mods,
    )?;
    // `breakdown.mod` (`CalcBreakdown.lua:73-83`), which needs increased and more modifiers, of
    // `CalcOffence.lua:1693` and `1656`.
    assert_eq!(
        lines(&out, "AuraEffectMod")?,
        [
            "1.20 ^8(increased/reduced)",
            "x 1.10 ^8(more/less)",
            "= 1.32"
        ]
    );
    assert_eq!(
        lines(&out, "ProjectileSpeedMod")?,
        [
            "1.30 ^8(increased/reduced)",
            "x 1.10 ^8(more/less)",
            "= 1.43"
        ]
    );
    Ok(())
}

#[test]
fn attack_emits_per_hand_stun_duration_and_knockback_distance_breakdowns() -> Result<(), String> {
    let (bases, skills) = dual_mace_data();
    let config = r#"<CustomModifierBlock title="T" enabled="true">50% increased Stun Duration
Knocks Enemies Back on Hit
50% increased Knockback Distance</CustomModifierBlock>"#;
    let out = calcs_output(
        &json!({ "bases": bases, "skills": skills }),
        DUAL_MACE_ITEMS,
        &gem_slot("DualStrike", false),
        config,
    )?;
    for hand in ["MainHand", "OffHand"] {
        assert_eq!(
            lines(&out, &format!("{hand}.EnemyStunDuration"))?,
            [
                "0.35s ^8(base duration)",
                "x 1.50 ^8(increased/reduced stun duration)",
                "= 0.52s",
            ]
        );
        let kb = out
            .breakdowns
            .as_ref()
            .and_then(|b| b.get(&format!("{hand}.KnockbackDistance")))
            .ok_or_else(|| format!("no {hand}.KnockbackDistance breakdown"))?;
        assert_eq!(kb.radius, Some(6.0));
    }
    Ok(())
}

#[test]
fn disabled_damage_type_lists_the_disabling_flag_modifiers() -> Result<(), String> {
    let (bases, skills) = dual_mace_data();
    let config = r#"<Input name="customMods" string="Deal no Physical Damage"/>"#;
    let out = calcs_output(
        &json!({ "bases": bases, "skills": skills }),
        DUAL_MACE_ITEMS,
        &gem_slot("DualStrike", false),
        config,
    )?;
    let phys = out
        .breakdowns
        .as_ref()
        .and_then(|b| b.get("MainHand.Physical"))
        .ok_or("no MainHand.Physical breakdown")?;
    assert_eq!(phys.lines, ["You can't deal Physical damage"]);
    assert_eq!(phys.mods.len(), 1);
    assert_eq!(phys.mods[0].mod_name, "DealNoPhysical");
    Ok(())
}
