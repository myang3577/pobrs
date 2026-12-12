//! Triggered skills: trigger rate, cooldowns, and automation.

use crate::{TestResult, data};

use crate::calc::fixtures::{
    SkillSpec, add_skill, assert_close, assert_global_trigger, eval_groups, set_skill_data,
    spell_group, ticks,
};
use serde_json::json;

#[test]
fn second_granted_effect_is_the_second_active_skill() -> TestResult {
    let mut bundle = data()?;
    for (id, damage) in [("PrimaryHit", 100.0), ("SecondaryHit", 300.0)] {
        let spec = SkillSpec::spell(id, "spell_min_fire", [damage, damage], "FireMin");
        add_skill(&mut bundle, &spec)?;
    }
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.granted_effect_id == "PrimaryHit")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SecondaryHit".to_owned());
    let dps = |index| -> Result<f64, Box<dyn std::error::Error>> {
        let group = spell_group("PrimaryHit", index);
        Ok(eval_groups(&group, &bundle)?.stat("TotalDPS"))
    };
    let ratio = dps(2)? / dps(1)?;
    assert!((ratio - 3.0).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

/// Game data with the spell `name` that has a 1 second cooldown, and no cast time if `instant`.
fn cooldown_spell_bundle(
    name: &str,
    instant: bool,
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spec = SkillSpec::spell(name, "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spec)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == name)
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(1.0);
    }
    if instant {
        skill.cast_time = Some(0.0);
    }
    Ok(bundle)
}

/// Evaluates a spell with a 1 second cooldown as the main skill.
fn cooldown_spell_output(
    name: &'static str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let tempest_shield = name == "Tempest Shield";
    let mut bundle = cooldown_spell_bundle(name, tempest_shield)?;
    if tempest_shield {
        set_skill_data(&mut bundle, name, "showAverage", &json!(true))?;
    }
    eval_groups(&spell_group(name, 1), &bundle)
}

#[test]
fn an_instant_triggered_skill_without_a_trigger_source_uses_its_cooldown() -> TestResult {
    let speed = |triggered: bool| -> Result<f64, Box<dyn std::error::Error>> {
        let name = "InstantSpell";
        let mut bundle = cooldown_spell_bundle(name, true)?;
        if triggered {
            set_skill_data(&mut bundle, name, "triggered", &json!(true))?;
        }
        Ok(eval_groups(&spell_group(name, 1), &bundle)?.stat("Speed"))
    };
    // Upstream divides by a cast time of 0, so the cooldown of 31 server ticks is the limit
    // (`CalcOffence.lua:2300, 2436-2466`). An instant skill that is not triggered has no speed.
    assert_close(speed(true)?, 1.0 / (31.0 * 0.033));
    assert_close(speed(false)?, 0.0);
    Ok(())
}

#[test]
fn tempest_shield_uses_trigger_timing_and_dps() -> TestResult {
    let out = cooldown_spell_output("Tempest Shield")?;
    // A cooldown of 1 second rounds up to 31 server ticks of 0.033 seconds.
    let cooldown = 31.0 * 0.033;
    for (key, value) in [
        ("Cooldown", cooldown),
        ("TriggerTime", cooldown),
        ("Time", cooldown),
        ("TriggerRateCap", 1.0 / cooldown),
        ("EffectiveSourceRate", 1.0 / cooldown),
        ("SkillTriggerRate", 1.0 / cooldown),
        ("Speed", 1.0 / cooldown),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {}",
            out.stat(key)
        );
    }
    assert!(out.stat("AverageDamage") > 0.0);
    assert_close(out.stat("CombinedAvg"), out.stat("TotalDPS"));
    // The trigger rate clears `skillData.showAverage` after the flag is set
    // (`CalcOffence.lua:362,2326`).
    assert!(out.skill.has_flag("showAverage"));
    assert!(!out.skill.has_flag("notAverage"));
    // Without a trigger support, the trigger has the name of the skill (`calcs.triggers`).
    assert_eq!(out.trigger_name.as_deref(), Some("Tempest Shield"));
    Ok(())
}

#[test]
fn automation_as_main_skill_is_never_triggered() -> TestResult {
    let out = cooldown_spell_output("Automation")?;
    // `skipEffectiveRate` sends the skill to the `SkillTriggerRate = 0` branch.
    let cooldown = 31.0 * 0.033;
    assert!((out.stat("TriggerRateCap") - 1.0 / cooldown).abs() < 1e-9);
    // The source rate is the cap even when the skill is never triggered (`CalcTriggers.lua:735`).
    assert!((out.stat("EffectiveSourceRate") - 1.0 / cooldown).abs() < 1e-9);
    assert_eq!(out.stat("SkillTriggerRate"), 0.0);
    assert_eq!(out.stat("Speed"), 0.0);
    Ok(())
}

fn set_cooldown(
    skill_id: &str,
    cooldown: f64,
    bundle: &mut pob_data_gen::game_data::GameDataBundle,
) -> TestResult {
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == skill_id)
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(cooldown);
    }
    Ok(())
}

/// A meta gem `Automation` with a 0.6 second cooldown that grants the trigger support, and a
/// spell with the given cooldown.
fn automation_bundle(
    spell_cooldown: f64,
    recovery: f64,
) -> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for spec in [
        SkillSpec::spell("Automation", "spell_min_fire", [1.0, 1.0], "FireMin"),
        SkillSpec::spell("RecallSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    ] {
        add_skill(&mut bundle, &spec)?;
    }
    let support = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(
            "SupportAutomation",
            &[],
            "cooldown_speed",
            [recovery, recovery],
            "CooldownRecovery",
            "INC",
        )
    };
    add_skill(&mut bundle, &support)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "SupportAutomation")
        .ok_or("missing support")?;
    "Automation".clone_into(&mut skill.name);
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.name == "Automation")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SupportAutomation".to_owned());
    set_cooldown("Automation", 0.6, &mut bundle)?;
    set_cooldown("RecallSpell", spell_cooldown, &mut bundle)?;
    Ok(bundle)
}

const GROUP: &str = r#"<Skill enabled="true" mainActiveSkill="2" slot=""><Gem nameSpec="Automation" skillId="Automation" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="RecallSpell" skillId="RecallSpell" level="1" quality="0" enabled="true" count="1"/></Skill>"#;

#[test]
fn automation_support_triggers_at_the_longer_cooldown() -> TestResult {
    let bundle = automation_bundle(4.0, 100.0)?;
    let out = eval_groups(GROUP, &bundle)?;
    // The support doubles cooldown recovery: 4 / 2 = 2 seconds against 0.6 / 2 = 0.3 seconds.
    assert_global_trigger(&out, ticks(2.0));
    Ok(())
}

#[test]
fn automation_trigger_cooldown_applies_when_the_spell_has_none() -> TestResult {
    let bundle = automation_bundle(0.1, 0.0)?;
    let out = eval_groups(GROUP, &bundle)?;
    let action = ticks(0.6);
    assert!((out.stat("SkillTriggerRate") - 1.0 / action).abs() < 1e-9);
    assert!(out.stat("TotalDPS") > 0.0);
    Ok(())
}

fn add_brand_stat_maps(consts: &mut pob_data_gen::constants::Poe1Constants) -> TestResult {
    for (stat, mapping) in [
        (
            "base_sigil_repeat_frequency_ms",
            json!({
                "skill_flag": null, "base": null, "value": null, "mult": null, "div": 1000.0,
                "groups": [],
                "mods": [{
                    "name": "SkillData", "mod_type": "LIST",
                    "value": {"key": "repeatFrequency"},
                    "flags": 0, "keyword_flags": 0, "tags": []
                }]
            }),
        ),
        (
            "base_number_of_sigils_allowed_per_target",
            json!({
                "skill_flag": null, "base": null, "value": null, "mult": null, "div": null,
                "groups": [],
                "mods": [{
                    "name": "BrandsAttachedLimit", "mod_type": "BASE", "value": null,
                    "flags": 0, "keyword_flags": 0, "tags": []
                }]
            }),
        ),
        (
            "freezing_pulse_damage_+%_final_at_long_range",
            json!({
                "skill_flag": null, "base": null, "value": null, "mult": null, "div": null,
                "groups": [],
                "mods": [{
                    "name": "EyeOfWinterRamp", "mod_type": "BASE", "value": null,
                    "flags": 0, "keyword_flags": 0, "tags": []
                }]
            }),
        ),
    ] {
        consts
            .skill_stat_map
            .insert(stat.to_owned(), serde_json::from_value(mapping)?);
    }
    Ok(())
}

fn arcanist_brand_bundle() -> Result<
    (
        pob_data_gen::game_data::GameDataBundle,
        pob_data_gen::constants::Poe1Constants,
    ),
    Box<dyn std::error::Error>,
> {
    let mut bundle = data()?;
    let mut consts = crate::constants()?;
    add_brand_stat_maps(&mut consts)?;

    let brand_active = SkillSpec {
        types: &["Spell", "Brand", "Duration"],
        ..SkillSpec::spell("BrandSupport", "brand_dummy", [0.0, 0.0], "Dummy")
    };
    add_skill(&mut bundle, &brand_active)?;
    let brand_skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "BrandSupport")
        .ok_or("missing BrandSupport")?;
    "Arcanist Brand".clone_into(&mut brand_skill.name);
    brand_skill.stat_sets[0].constant_stats = serde_json::from_value(json!([
        {"key": "base_sigil_repeat_frequency_ms", "value": 1000.0},
        {"key": "base_number_of_sigils_allowed_per_target", "value": 1.0}
    ]))?;
    brand_skill.stat_sets[0].stat_map.clear();

    let brand_sup = SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(
            "SupportBrandSupport",
            &["Triggerable", "Spell", "AND"],
            "support_brand_damage_+%_final",
            [-50.0, -50.0],
            "TriggeredDamage",
            "MORE",
        )
    };
    add_skill(&mut bundle, &brand_sup)?;
    let sup_skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "SupportBrandSupport")
        .ok_or("missing SupportBrandSupport")?;
    "Arcanist Brand".clone_into(&mut sup_skill.name);
    sup_skill.add_flags.push("brand".to_owned());
    set_skill_data(
        &mut bundle,
        "SupportBrandSupport",
        "triggeredByBrand",
        &json!(true),
    )?;
    let brand_gem = bundle
        .gems
        .iter_mut()
        .find(|g| g.granted_effect_id == "BrandSupport")
        .ok_or("missing BrandSupport gem")?;
    brand_gem.secondary_granted_effect_id = Some("SupportBrandSupport".to_owned());

    let eow = SkillSpec {
        types: &["Spell", "Damage", "Projectile", "Cold", "Triggerable"],
        ..SkillSpec::spell("EyeOfWinter", "spell_min_cold", [100.0, 100.0], "ColdMin")
    };
    add_skill(&mut bundle, &eow)?;
    let eow_skill = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "EyeOfWinter")
        .ok_or("missing EyeOfWinter")?;
    eow_skill.stat_sets[0].constant_stats = serde_json::from_value(json!([
        {"key": "freezing_pulse_damage_+%_final_at_long_range", "value": 200.0}
    ]))?;
    eow_skill.base_mods = serde_json::from_value(json!([
        {"name": "ColdMax", "mod_type": "BASE", "value": 100.0, "flags": 0, "keyword_flags": 0, "tags": []}
    ]))?;
    Ok((bundle, consts))
}

#[test]
fn arcanist_brand_triggers_with_triggerbots_brand_speed_and_eye_of_winter_ramp() -> TestResult {
    use crate::calc::fixtures::{START_NODE, eval_main};
    use crate::{Node, Spec};

    let (bundle, consts) = arcanist_brand_bundle()?;
    let group = r#"<Skill enabled="true" mainActiveSkill="2" slot="Body Armour"><Gem nameSpec="Arcanist Brand" skillId="BrandSupport" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="EyeOfWinter" skillId="EyeOfWinter" level="1" quality="0" enabled="true" count="1"/></Skill>"#;
    let nodes = [
        START_NODE,
        Node(
            2,
            "BrandSpeed",
            "notable",
            &[
                "50% increased Cast Speed with Brand Skills",
                "100% increased Brand Damage",
            ],
        ),
        Node(
            3,
            "Triggerbots",
            "notable",
            &["Triggers Level 20 Summon Triggerbots when Allocated"],
        ),
    ];
    let cfg = &[
        r#"<Input name="enemyColdResist" number="0"/>"#,
        r#"<Input name="projectileDistance" number="30"/>"#,
    ];

    let no_bots = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: group,
            config: cfg,
            ..Spec::default()
        },
        &nodes,
    )?;
    // 1.0/s * 1.5 (brand cast speed) = 1.5/s source rate; the 1000-step rotation sim fires 1001
    // times at 1/1.5s step -> 1.5 * 1001 / 1000 = 1.5015/s.
    assert_close(no_bots.stat("EffectiveSourceRate"), 1.5);
    assert_close(no_bots.stat("SkillTriggerRate"), 1.5 * 1.001);
    // Non-crit: 100 * 2.0 (Brand Damage) * 0.5 (-50% TriggeredDamage) * 2.0 (ramp) = 200.
    // With 6% spell crit at 1.5x mult: 200 * (1 + 0.06 * 0.5) = 206.
    assert_close(no_bots.stat("AverageHit"), 206.0);
    assert_eq!(no_bots.trigger_name.as_deref(), Some("Arcanist Brand"));

    let with_bots = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2, 3],
            groups: group,
            config: cfg,
            ..Spec::default()
        },
        &nodes,
    )?;
    // Triggerbots double the spell trigger rate.
    assert_close(with_bots.stat("SkillTriggerRate"), 3.0 * 1.001);
    assert_close(with_bots.stat("TotalDPS"), no_bots.stat("TotalDPS") * 2.0);
    Ok(())
}

#[test]
fn arcanist_brand_only_rotates_skills_from_its_own_socket_group() -> TestResult {
    use crate::calc::fixtures::{START_NODE, eval_main};
    use crate::{Node, Spec};

    let (bundle, consts) = arcanist_brand_bundle()?;
    let brand_group = r#"<Skill enabled="true" mainActiveSkill="2" slot="Body Armour"><Gem nameSpec="Arcanist Brand" skillId="BrandSupport" level="1" quality="0" enabled="true" count="1"/><Gem nameSpec="EyeOfWinter" skillId="EyeOfWinter" level="1" quality="0" enabled="true" count="1"/></Skill>"#;
    // A second brand group in the same slot must not join the first group's rotation.
    let groups = format!("{brand_group}{brand_group}");
    let nodes = [
        START_NODE,
        Node(
            2,
            "BrandSpeed",
            "notable",
            &["50% increased Cast Speed with Brand Skills"],
        ),
    ];
    let out = eval_main(
        &bundle,
        &consts,
        &Spec {
            nodes: &[2],
            groups: &groups,
            config: &[r#"<Input name="projectileDistance" number="30"/>"#],
            ..Spec::default()
        },
        &nodes,
    )?;
    assert_close(out.stat("EffectiveSourceRate"), 1.5);
    assert_close(out.stat("SkillTriggerRate"), 1.5 * 1.001);
    Ok(())
}

#[test]
fn lioneyes_paws_gives_the_skill_that_it_triggers_a_cooldown() -> TestResult {
    use crate::calc::fixtures::{START_NODE, eval_bundle};
    use crate::{Gear, Spec, item};

    // A bow attack that the item triggers and that also triggers it.
    let mut value = serde_json::to_value(data()?)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let mut shot = skills
        .iter()
        .find(|skill| skill["id"] == "TestStrike")
        .cloned()
        .ok_or("missing TestStrike")?;
    shot["id"] = json!("RainShot");
    shot["name"] = json!("RainShot");
    let types = ["Attack", "Projectile", "RangedAttack"];
    shot["skill_types"] = json!(types);
    shot["stat_sets"][0]["base_flags"] = json!(crate::skill_flags(&types));
    skills.push(shot);
    let bases = value["bases"].as_array_mut().ok_or("missing bases")?;
    let mut bow = bases
        .iter()
        .find(|base| base["name"] == "Rusted Sword")
        .cloned()
        .ok_or("missing weapon base")?;
    bow["name"] = json!("Short Bow");
    bow["item_type"] = json!("Bow");
    bases.push(bow);
    let bundle = serde_json::from_value(value)?;
    let paws = "Rarity: UNIQUE\nLioneye's Paws\nPlate Vest\nItem Level: 80\nImplicits: 0\n\
        Trigger Level 1 RainShot when you Attack with a Bow";
    let gear = [
        Gear {
            slot: "Weapon 1",
            text: item("Short Bow", &[]),
        },
        Gear {
            slot: "Body Armour",
            text: paws.to_owned(),
        },
    ];
    let groups = r#"<Skill enabled="true" slot="Body Armour" source="Item:2:Lioneye's Paws, Plate Vest"><Gem nameSpec="RainShot" skillId="RainShot" level="1" quality="0" enabled="true" count="1"/></Skill><Skill enabled="true" slot="Weapon 1"><Gem nameSpec="RainShot" skillId="RainShot" level="1" quality="0" enabled="true" count="1"/></Skill>"#;
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    // One second, rounded up to a server tick (`CalcTriggers.lua:975`).
    assert_close(
        out.stat("Cooldown"),
        (1.0_f64 * 1000.0 / 33.0).ceil() * 33.0 / 1000.0,
    );
    Ok(())
}
