//! Config inputs and wordings that name random elements, banners, and quests.

use crate::common::builders::num;
use crate::common::real_data::{eval_real, shipped};
use crate::common::{eval_build, fire_spell, gem_slot, skill_def};
use crate::skills::skill_base_mods::base_mod;
use pob_core::mod_db::{ModTag, ModType};
use pob_poe2::mod_parser::parse_mod;
use serde_json::json;

#[test]
fn adrenaline_config_grants_damage_speed_and_physical_damage_reduction() -> Result<(), String> {
    let skills = json!([fire_spell("TestSpell", 100.0, 100.0)]);
    let group = gem_slot("TestSpell", false);
    let base = eval_build(&skills, &json!([]), "", &group, "")?;
    let out = eval_build(
        &skills,
        &json!([]),
        "",
        &group,
        r#"<Input name="buffAdrenaline" boolean="true"/>"#,
    )?;
    assert_eq!(num(&out, "AverageHit")?, 2.0 * num(&base, "AverageHit")?);
    assert_eq!(num(&out, "Speed")?, 1.25);
    assert_eq!(num(&out, "MovementSpeedMod")?, 1.25);
    assert_eq!(num(&out, "BasePhysicalDamageReduction")?, 10.0);
    Ok(())
}

#[test]
fn chaotic_might_config_gains_extra_chaos_from_physical_damage() -> Result<(), String> {
    let skills = json!([skill_def(
        "TestSpell",
        Some(1.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([{ "key": "min_phys", "value": 100.0 }, { "key": "max_phys", "value": 100.0 }]),
    )]);
    let group = gem_slot("TestSpell", false);
    let out = eval_build(
        &skills,
        &json!([]),
        "",
        &group,
        r#"<Input name="buffChaoticMight" boolean="true"/><Input name="enemyIsBoss" string="None"/>"#,
    )?;
    assert_eq!(num(&out, "ChaosHitAverage")?, 30.0);
    Ok(())
}

fn has_close_range(tags: &[ModTag]) -> bool {
    tags.iter()
        .any(|tag| matches!(tag, ModTag::Condition { var, .. } if var == "AtCloseRange"))
}

#[test]
fn close_range_accuracy_is_accuracy_vs_enemy() {
    for (line, mod_type, value) in [
        (
            "16% increased Accuracy Rating at Close Range",
            ModType::Inc,
            16.0,
        ),
        (
            "10% more Accuracy Rating at Close Range",
            ModType::More,
            10.0,
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        let parsed = &result.mods[0];
        assert_eq!(parsed.name, "AccuracyVsEnemy", "{line}");
        assert_eq!(parsed.mod_type, mod_type, "{line}");
        assert_eq!(parsed.value.as_number(), Some(value), "{line}");
        assert!(has_close_range(&parsed.tags), "{line}");
    }
}

#[test]
fn gain_as_extra_random_element() {
    let plain = parse_mod("Gain 8% of Damage as Extra Damage of a random Element");
    assert!(plain.is_complete());
    assert_eq!(plain.mods[0].name, "DamageGainAsRandom");
    assert_eq!(plain.mods[0].value.as_number(), Some(8.0));
    assert_eq!(plain.mods[0].tags.len(), 0);

    let form =
        parse_mod("Gain 8% of Damage as Extra Damage of a random Element while Shapeshifted");
    assert!(form.is_complete());
    assert_eq!(form.mods[0].name, "DamageGainAsRandom");
    assert!(
        form.mods[0]
            .tags
            .iter()
            .any(|tag| matches!(tag, ModTag::Condition { var, .. } if var == "Shapeshifted"))
    );

    let typed = parse_mod("Gain 8% of Fire Damage as Extra Damage of a random Element");
    assert_eq!(typed.mods[0].name, "FireDamageGainAsRandom");
}

/// Average hit of a 100 fire damage spell with `DamageGainAsRandom` 30 and 100% increased fire
/// damage, for the given `physMode` input.
fn random_gain_hit(phys_mode: &str) -> Result<f64, String> {
    let mut skill = fire_spell("RandomGainSpell", 100.0, 100.0);
    skill["stat_sets"][0]["base_mods"] = json!([
        base_mod("DamageGainAsRandom", "BASE", 30.0),
        base_mod("FireDamage", "INC", 100.0)
    ]);
    let config = format!(r#"<Input name="physMode" string="{phys_mode}"/>"#);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("RandomGainSpell", false),
        &config,
    )?;
    num(&out, "AverageHit")
}

#[test]
fn gain_as_random_element_splits_in_thirds_on_average() -> Result<(), String> {
    // The enemy resists 50% of each element. Fire: (100 + 10) * 2, cold: 10, lightning: 10.
    assert!((random_gain_hit("AVERAGE")? - 120.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn gain_as_random_element_gives_the_full_value_to_the_chosen_element() -> Result<(), String> {
    // Fire: 100 * 2 and cold: 30.
    assert!((random_gain_hit("COLD")? - 115.0).abs() < 1e-6);
    assert!((random_gain_hit("LIGHTNING")? - 115.0).abs() < 1e-6);
    // Fire: (100 + 30) * 2.
    assert!((random_gain_hit("FIRE")? - 130.0).abs() < 1e-6);
    // An unknown mode adds nothing: fire only, (100) * 2 halved by the resistance.
    assert!((random_gain_hit("UNKNOWN")? - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn banner_skills_aura_magnitudes() {
    let result = parse_mod("Banner Skills have 15% increased Aura Magnitudes");
    assert!(result.is_complete());
    // Upstream names the banner wording `AuraEffect`, not `Magnitude` (`ModCache.lua`).
    assert_eq!(result.mods[0].name, "AuraEffect");
    assert_eq!(result.mods[0].mod_type, ModType::Inc);
    assert_eq!(result.mods[0].value.as_number(), Some(15.0));
    assert!(matches!(
        result.mods[0].tags.as_slice(),
        [ModTag::SkillType { neg: false, .. }]
    ));
}

#[test]
fn magnitude_wording_suffix_picks_the_stat() {
    for (line, name) in [
        ("Aura Skills have 15% increased Magnitudes", "Magnitude"),
        (
            "Aura Skills have 15% increased Aura Magnitudes",
            "AuraEffect",
        ),
        ("Banner Skills have 15% increased Magnitudes", "Magnitude"),
        (
            "Banner Skills have 15% increased Aura Magnitudes",
            "AuraEffect",
        ),
    ] {
        let result = parse_mod(line);
        assert!(result.is_complete(), "{line}");
        assert_eq!(result.mods[0].name, name, "{line}");
        assert_eq!(result.mods[0].value.as_number(), Some(15.0), "{line}");
    }
}

/// Upstream has no quest options, so the quest rewards that older builds saved have no effect.
#[test]
fn saved_quest_rewards_have_no_effect() -> Result<(), String> {
    let life_inc = |name: &str| -> Result<f64, String> {
        let config = format!(r#"<Input name="{name}" string="25% increased maximum Life"/>"#);
        let out = eval_build(&json!([]), &json!([]), "", "", &config)?;
        num(&out, "Life")
    };
    let baseline = life_inc("unrelated")?;
    for name in [
        "questAct 3Venom CryptsVenom Draught",
        "questAct3NormalThe Venom Crypts",
        "questEpilog",
    ] {
        assert_eq!(life_inc(name)?, baseline, "{name}");
    }
    Ok(())
}

/// Real-data check: the shipped `PoE` 2 config options have no quest sections or options, Spirit
/// starts at 0 without quest rewards, and saved quest inputs from older builds have no effect.
#[test]
fn shipped_config_has_no_quest_rows_and_ignores_saved_quest_inputs() -> Result<(), String> {
    let sections = &shipped()?.data.config_options;
    assert!(
        !sections
            .iter()
            .any(|s| s.name.to_ascii_lowercase().contains("quest"))
    );
    assert!(
        !sections
            .iter()
            .flat_map(|s| &s.options)
            .any(|o| o.name.to_ascii_lowercase().starts_with("quest"))
    );

    let baseline = eval_real("", "", "", "")?;
    assert_eq!(num(&baseline, "Spirit")?, 0.0);
    let with_old_quests = eval_real(
        "",
        "",
        "",
        r#"<Input name="questAct 3Venom CryptsVenom Draught" string="25% increased maximum Life"/>
           <Input name="questAct3NormalThe Venom Crypts" string="+30 to Spirit"/>
           <Input name="questEpilog" string="+10% to all Elemental Resistances"/>"#,
    )?;
    for stat in [
        "Life",
        "Spirit",
        "FireResist",
        "ColdResist",
        "LightningResist",
    ] {
        assert_eq!(
            num(&with_old_quests, stat)?,
            num(&baseline, stat)?,
            "{stat}"
        );
    }
    Ok(())
}

/// Average hit of a 100 fire damage spell with 100% increased damage per Sigil of Power stage.
fn sigil_stage_hit(config: &str) -> Result<f64, String> {
    let mut skill = fire_spell("SigilStageSpell", 100.0, 100.0);
    let mut stage_mod = base_mod("Damage", "INC", 100.0);
    stage_mod["tags"] = json!([{ "type": "Multiplier", "var": "SigilOfPowerStage" }]);
    skill["stat_sets"][0]["base_mods"] = json!([stage_mod]);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("SigilStageSpell", false),
        config,
    )?;
    num(&out, "AverageHit")
}

#[test]
fn sigil_of_power_stages_default_to_one_and_keep_an_explicit_zero() -> Result<(), String> {
    let unset = sigil_stage_hit("")?;
    let one = sigil_stage_hit(r#"<Input name="sigilOfPowerStages" number="1"/>"#)?;
    let zero = sigil_stage_hit(r#"<Input name="sigilOfPowerStages" number="0"/>"#)?;
    assert!((unset - one).abs() < 1e-6);
    assert!(unset > zero);
    Ok(())
}

fn grenade_hit(config: &str) -> Result<f64, String> {
    let mut skill = fire_spell("GrenadeSpell", 100.0, 100.0);
    skill["skill_types"] = json!(["Spell", "Damage", "Fire", "Grenade"]);
    let mut other = fire_spell("OtherGrenade", 100.0, 100.0);
    other["skill_types"] = json!(["Spell", "Damage", "Fire", "Grenade"]);
    let groups = format!(
        "{}{}",
        gem_slot("GrenadeSpell", false),
        gem_slot("OtherGrenade", false)
    );
    let out = eval_build(&json!([skill, other]), &json!([]), "", &groups, config)?;
    num(&out, "AverageHit")
}

#[test]
fn extra_damage_per_grenade_type_uses_the_placeholder_count_and_the_grenade_types()
-> Result<(), String> {
    let line = "Gain 100% of Damage as Extra Fire Damage for every different Grenade fired in the past 8 seconds";
    let custom = format!(r#"<Input name="customMods" string="{line}"/>"#);
    let plain = grenade_hit("")?;
    // The placeholder applies when no input exists.
    let placeholder = r#"<Placeholder name="multiplierDifferentGrenadeFired" number="1"/>"#;
    let gained = grenade_hit(&format!("{custom}{placeholder}"))?;
    assert!((gained / plain - 2.0).abs() < 1e-9, "{plain} vs {gained}");
    // An input takes precedence over the placeholder.
    let input = r#"<Input name="multiplierDifferentGrenadeFired" number="2"/>"#;
    let given = grenade_hit(&format!("{custom}{placeholder}{input}"))?;
    assert!((given / plain - 3.0).abs() < 1e-9, "{plain} vs {given}");
    let zero = r#"<Input name="multiplierDifferentGrenadeFired" number="0"/>"#;
    let fallback = grenade_hit(&format!("{custom}{placeholder}{zero}"))?;
    assert!((fallback - gained).abs() < 1e-9);
    Ok(())
}

#[test]
fn disabled_main_group_counts_fired_skill_types() -> Result<(), String> {
    for (kind, line, input) in [
        (
            "Grenade",
            "Gain 100% of Damage as Extra Fire Damage for every different Grenade fired in the past 8 seconds",
            "multiplierDifferentGrenadeFired",
        ),
        (
            "CrossbowAmmoSkill",
            "Gain 100% of Damage as Extra Fire Damage for each type of ammunition fired in the past 8 seconds",
            "multiplierDifferentAmmoFired",
        ),
    ] {
        let mut skill = fire_spell("FiredSpell", 100.0, 100.0);
        skill["skill_types"] = json!(["Spell", "Damage", "Fire", kind]);
        let config = format!(
            r#"<Input name="customMods" string="{line}"/><Input name="{input}" number="1"/>"#
        );
        let calc = |enabled: bool| -> Result<f64, String> {
            let group = gem_slot("FiredSpell", false).replacen(
                "enabled=\"true\"",
                &format!("enabled=\"{enabled}\""),
                1,
            );
            let out = eval_build(&json!([skill]), &json!([]), "", &group, &config)?;
            num(&out, "AverageHit")
        };
        let enabled = calc(true)?;
        let disabled = calc(false)?;
        assert!(enabled > 50.0, "{kind}: {enabled}");
        assert!(
            (enabled - disabled).abs() < 1e-9,
            "{kind}: {enabled} vs {disabled}"
        );
    }
    Ok(())
}

#[test]
fn mana_regeneration_increases_apply_to_rage_regeneration() -> Result<(), String> {
    let config = r#"<Input name="customMods" string="Increases and Reductions to Mana Regeneration Rate also apply to Rage Regeneration Rate&#10;123% increased Mana Regeneration Rate"/>"#;
    let out = eval_build(&json!([]), &json!([]), "", "", config)?;
    assert_eq!(num(&out, "RageRegenInc")?, 123.0);
    Ok(())
}

#[test]
fn stationary_seconds_input_enables_while_stationary_modifiers() -> Result<(), String> {
    let custom = r#"<Input name="customMods" string="+7 to Strength while Stationary"/>"#;
    let strength = |input: &str| -> Result<f64, String> {
        let out = eval_build(&json!([]), &json!([]), "", "", &format!("{custom}{input}"))?;
        num(&out, "Str")
    };
    let base = strength("")?;
    let stationary = r#"<Input name="conditionStationary" number="3"/>"#;
    assert!((strength(stationary)? - base - 7.0).abs() < 1e-9);
    let zero = r#"<Input name="conditionStationary" number="0"/>"#;
    assert!((strength(zero)? - base).abs() < 1e-9);
    let legacy = r#"<Input name="conditionStationary" boolean="true"/>"#;
    assert!((strength(legacy)? - base - 7.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn the_max_hit_warcry_mode_shows_the_hit_instead_of_the_damage_per_second() -> Result<(), String> {
    let skills = json!([fire_spell("TestSpell", 100.0, 100.0)]);
    let eval = |mode: &str| {
        let config = format!(
            r#"<Input name="warcryMode" string="{mode}"/>
            <Input name="buffAdrenaline" boolean="true"/>"#
        );
        let group = gem_slot("TestSpell", false);
        eval_build(&skills, &json!([]), "", &group, &config)
    };
    let average = eval("AVERAGE")?;
    assert!(num(&average, "CombinedDPS")? >= num(&average, "TotalDPS")?);
    let max_hit = eval("MAX")?;
    assert!(num(&max_hit, "TotalDPS")? > num(&max_hit, "AverageDamage")?);
    assert_eq!(
        num(&max_hit, "CombinedDPS")?,
        num(&max_hit, "AverageDamage")?
    );
    Ok(())
}
