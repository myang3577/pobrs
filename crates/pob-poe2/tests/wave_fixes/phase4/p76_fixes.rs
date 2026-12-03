//! Regression tests for the wave 16 review fixes and the p4-76 parity fixes.

use super::super::wave7_helpers::num;
use super::skill_base_mods::base_mod;
use crate::common::{eval_build, gem_slot, skill_with_stat_map};
use serde_json::{Value, json};

pub(super) fn totem_skill(limit: f64) -> Value {
    let mut skill = skill_with_stat_map(
        "TotemSkill",
        Some(1.0),
        &["Spell", "Damage", "Fire"],
        &["spell", "hit", "totem"],
        &json!([{ "key": "min_fire", "value": 100.0 }, { "key": "max_fire", "value": 100.0 }]),
        &json!({}),
    );
    skill["stat_sets"][0]["base_mods"] = json!([
        base_mod("ActiveTotemLimit", "BASE", limit),
        base_mod("TotemPlacementTime", "BASE", 0.6),
    ]);
    skill
}

#[test]
fn p76_totem_outputs_use_the_totem_limit() -> Result<(), String> {
    let out = eval_build(
        &json!([totem_skill(2.0)]),
        &json!([]),
        "",
        &gem_slot("TotemSkill", false),
        "",
    )?;
    assert_eq!(num(&out, "ActiveTotemLimit")?, 2.0);
    assert_eq!(num(&out, "TotemsSummoned")?, 2.0);
    let (speed, time) = (
        num(&out, "TotemPlacementSpeed")?,
        num(&out, "TotemPlacementTime")?,
    );
    assert!(
        speed > 0.0 && (speed * time - 1.0).abs() < 1e-9,
        "{speed} {time}"
    );
    Ok(())
}

#[test]
fn p76_totems_summoned_input_overrides_the_limit() -> Result<(), String> {
    let cfg = r#"<Input name="TotemsSummoned" number="5"/>"#;
    let out = eval_build(
        &json!([totem_skill(2.0)]),
        &json!([]),
        "",
        &gem_slot("TotemSkill", false),
        cfg,
    )?;
    assert_eq!(num(&out, "TotemsSummoned")?, 5.0);
    assert_eq!(num(&out, "ActiveTotemLimit")?, 2.0);
    Ok(())
}

#[test]
fn p76_player_per_totem_mods_read_the_summoned_totems_before_defence() -> Result<(), String> {
    let life = |custom: &str| -> Result<f64, String> {
        let cfg = format!(r#"<Input name="customMods" string="{custom}"/>"#);
        let out = eval_build(
            &json!([totem_skill(3.0)]),
            &json!([]),
            "",
            &gem_slot("TotemSkill", false),
            &cfg,
        )?;
        num(&out, "Life")
    };
    let base = life("")?;
    let with_mod = life("+10 to maximum Life per Summoned Totem")?;
    // Three totems add 30 before the life multipliers. Zero totems would add nothing.
    assert!(with_mod >= base + 30.0, "{base} -> {with_mod}");
    Ok(())
}

#[test]
fn p76_chill_magnitude_uses_the_main_skill_modifiers() -> Result<(), String> {
    let mut skill = totem_skill(1.0);
    skill["stat_sets"][0]["base_mods"] = json!([base_mod("EnemyChillMagnitude", "MORE", 50.0)]);
    let cfg = r#"<Input name="conditionEnemyChilled" boolean="true"/>"#;
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("TotemSkill", false),
        cfg,
    )?;
    // Base chill is 30. The skill makes it 50% more effective.
    assert_eq!(num(&out, "CurrentChill")?, 45.0);
    Ok(())
}

#[test]
fn p76_blind_effect_scales_the_enemy_blind_penalty() -> Result<(), String> {
    let eval = |custom: &str| -> Result<(f64, f64), String> {
        let cfg = format!(
            r#"<Input name="conditionEnemyBlinded" boolean="true"/><Input name="customMods" string="+300 to Evasion Rating{custom}"/>"#
        );
        let out = eval_build(
            &json!([totem_skill(1.0)]),
            &json!([]),
            "",
            &gem_slot("TotemSkill", false),
            &cfg,
        )?;
        Ok((num(&out, "BlindEffectMod")?, num(&out, "EvadeChance")?))
    };
    let (base_mod, base_evade) = eval("")?;
    let (inc_mod, inc_evade) = eval("&#10;20% increased Blind Effect")?;
    assert_eq!(base_mod, 100.0);
    assert_eq!(inc_mod, 120.0);
    // A stronger Blind lowers the enemy accuracy more, so the evade chance rises.
    assert!(inc_evade > base_evade, "{base_evade} {inc_evade}");
    Ok(())
}
