//! Totem limits, per-totem modifiers, chill magnitude, and blind effect.

use crate::common::builders::num;
use crate::common::{
    eval_build, eval_build_with_gems, gem_slot, global_mod_skill, skill_with_stat_map,
};
use crate::skills::skill_base_mods::base_mod;
use serde_json::{Value, json};

pub(crate) fn totem_skill(limit: f64) -> Value {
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
fn totem_outputs_use_the_totem_limit() -> Result<(), String> {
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
fn totems_summoned_input_overrides_the_limit() -> Result<(), String> {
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
fn disabled_totem_skill_emits_no_totem_limit() -> Result<(), String> {
    // Upstream wipes `skillFlags` on disabled skills (`CalcActiveSkill.lua:731-733`), so
    // `CalcPerform.lua:1369` does not set `ActiveTotemLimit` or `TotemsSummoned`.
    let cfg = r#"<Input name="customMods" string="Your Spells are disabled"/>"#;
    let out = eval_build(
        &json!([totem_skill(2.0)]),
        &json!([]),
        "",
        &gem_slot("TotemSkill", false),
        cfg,
    )?;
    assert_eq!(out.number("ActiveTotemLimit"), None);
    assert_eq!(out.number("TotemsSummoned"), None);
    Ok(())
}

#[test]
fn player_per_totem_mods_read_the_summoned_totems_before_defense() -> Result<(), String> {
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
fn chill_magnitude_uses_the_main_skill_modifiers() -> Result<(), String> {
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
fn blind_effect_scales_the_enemy_blind_penalty() -> Result<(), String> {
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

#[test]
fn damaging_ailment_stacks_multiply_by_the_summoned_totems() -> Result<(), String> {
    let stack_potential = |totems: f64| -> Result<f64, String> {
        let mut skill = totem_skill(totems);
        skill["stat_sets"][0]["constant_stats"] = json!([
            { "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }
        ]);
        skill["stat_sets"][0]["base_mods"] = json!([
            base_mod("ActiveTotemLimit", "BASE", totems),
            base_mod("PoisonChance", "BASE", 100.0),
        ]);
        let out = eval_build(
            &json!([skill]),
            &json!([]),
            "",
            &gem_slot("TotemSkill", false),
            r#"<Input name="enemyArmour" number="0"/>"#,
        )?;
        num(&out, "PoisonStackPotential")
    };
    let one = stack_potential(1.0)?;
    assert!(one > 0.0, "one totem stack potential is {one}");
    let three = stack_potential(3.0)?;
    assert!((three - 3.0 * one).abs() < 1e-6, "{one} -> {three}");
    Ok(())
}

/// Totem fire resistance and player fire resistance of a totem build with `auras` copies of an
/// aura that gives 20% fire resistance, optionally with `auraCannotAffectSelf`.
fn aura_resistances(auras: usize, cannot_affect_self: bool) -> Result<(f64, f64), String> {
    let mut aura = global_mod_skill(
        "ResistAura",
        &["Spell", "Aura"],
        ("aura_resist", 20.0),
        ("FireResist", "BASE"),
        ("Aura", "Resist Aura"),
    );
    if cannot_affect_self {
        aura["stat_sets"][0]["base_mods"] = json!([{
            "name": "SkillData", "mod_type": "LIST",
            "value": { "key": "auraCannotAffectSelf", "value": 1.0 },
            "flags": 0, "keyword_flags": 0, "tags": []
        }]);
    }
    let mut skill_block = gem_slot("TotemSkill", false);
    for _ in 0..auras {
        skill_block.push_str(&gem_slot("ResistAura", true));
    }
    let out = eval_build(
        &json!([totem_skill(1.0), aura]),
        &json!([]),
        "",
        &skill_block,
        "",
    )?;
    Ok((num(&out, "TotemFireResist")?, num(&out, "FireResist")?))
}

#[test]
fn totem_aura_copy_ignores_aura_cannot_affect_self() -> Result<(), String> {
    let (totem_base, player_base) = aura_resistances(0, false)?;
    let (totem, player) = aura_resistances(1, false)?;
    assert_eq!((totem - totem_base, player - player_base), (20.0, 20.0));
    let (totem, player) = aura_resistances(1, true)?;
    assert_eq!((totem - totem_base, player - player_base), (20.0, 0.0));
    Ok(())
}

#[test]
fn duplicate_totem_auras_do_not_stack() -> Result<(), String> {
    let (totem_base, _) = aura_resistances(0, false)?;
    let (totem, _) = aura_resistances(2, false)?;
    assert_eq!(totem - totem_base, 20.0);
    Ok(())
}

#[test]
fn auras_for_allies_also_affect_the_totems_of_the_main_skill() -> Result<(), String> {
    let resist = |line: &str| -> Result<f64, String> {
        let config = format!(r#"<Input name="customMods" string="{line}"/>"#);
        let slot = gem_slot("TotemSkill", false);
        let skills = json!([totem_skill(2.0)]);
        let out = eval_build(&skills, &json!([]), "", &slot, &config)?;
        num(&out, "TotemFireResistTotal")
    };
    let aura = "You and Allies in your Presence have +10% to all Elemental Resistances";
    assert_eq!(resist(aura)? - resist("")?, 10.0);
    assert_eq!(resist("+10% to all Elemental Resistances")?, resist("")?);
    Ok(())
}

#[test]
fn the_used_by_totem_type_alone_does_not_make_a_totem_skill() -> Result<(), String> {
    // Molten Effusion has the `UsedByTotem` type but no `totem` base flag. Upstream reads the flag
    // only from the base flags and the `addFlags` of supports, so the skill has no totem limit
    // that would scale its ailments to zero.
    let mut skill = totem_skill(2.0);
    skill["skill_types"] = json!(["Spell", "Damage", "Fire", "UsedByTotem"]);
    skill["stat_sets"][0]["base_flags"] = json!(["spell", "hit"]);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("TotemSkill", false),
        "",
    )?;
    assert_eq!(out.number("ActiveTotemLimit"), None);
    assert_eq!(out.number("TotemsSummoned"), None);
    Ok(())
}

#[test]
fn ballista_and_secondary_projectile_use_0_65_totem_life_multiplier() -> Result<(), String> {
    let ballista = |id: &str, types: &[&str]| {
        let mut skill = totem_skill(1.0);
        skill["id"] = json!(id);
        skill["name"] = json!(id);
        skill["skill_types"] = json!(types);
        skill
    };
    let mut siege = ballista("SiegeBallistaPlayer", &["SummonsTotem"]);
    siege["skill_totem_id"] = json!(19);
    let siege_proj = ballista("SiegeBallistaProjectilePlayer", &["UsedByTotem"]);
    let mut artillery = ballista("ArtilleryBallistaPlayer", &["SummonsTotem"]);
    artillery["skill_totem_id"] = json!(22);
    let skills = json!([siege, siege_proj, artillery]);
    let gems = json!([
        {
            "id": "Metadata/Items/Gems/SkillGemArtilleryBallista",
            "game_id": "Metadata/Items/Gems/SkillGemArtilleryBallista",
            "name": "Siege Ballista",
            "granted_effect_id": "SiegeBallistaPlayer",
            "additional_granted_effect_ids": ["SiegeBallistaProjectilePlayer"],
            "is_support": false,
            "tags": ["totem", "attack"],
            "natural_max_level": 20,
            "req_str": 50,
            "req_dex": 50,
            "req_int": 0
        },
        {
            "id": "Metadata/Items/Gems/SkillGemRipwireBallista",
            "game_id": "Metadata/Items/Gems/SkillGemRipwireBallista",
            "name": "Artillery Ballista",
            "granted_effect_id": "ArtilleryBallistaPlayer",
            "additional_granted_effect_ids": [],
            "is_support": false,
            "tags": ["totem", "attack"],
            "natural_max_level": 20,
            "req_str": 50,
            "req_dex": 50,
            "req_int": 0
        }
    ]);
    let run = |gem_id: &str, skill_id: &str, main_active: usize| -> Result<f64, String> {
        let slot = format!(
            r#"<Skill enabled="true" mainActiveSkill="{main_active}">
                <Gem skillId="{skill_id}" gemId="{gem_id}" nameSpec="{skill_id}" level="1" quality="0" enabled="true"/>
               </Skill>"#
        );
        let out = eval_build_with_gems(&skills, &gems, &json!([]), "", &slot, "")?;
        num(&out, "TotemLife")
    };
    // Level 1 ally life is 100, multiplied by 0.65 for Siege/Artillery Ballista (`totemLifeMult`).
    let siege_gem = "Metadata/Items/Gems/SkillGemArtilleryBallista";
    let artillery_gem = "Metadata/Items/Gems/SkillGemRipwireBallista";
    assert_eq!(run(siege_gem, "SiegeBallistaPlayer", 1)?, 65.0);
    assert_eq!(run(siege_gem, "SiegeBallistaPlayer", 2)?, 65.0);
    assert_eq!(run(artillery_gem, "ArtilleryBallistaPlayer", 1)?, 65.0);
    Ok(())
}
