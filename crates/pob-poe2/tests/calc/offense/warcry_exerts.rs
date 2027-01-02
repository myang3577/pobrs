//! Warcry speed and exerted attacks. Warcries exert melee attacks only. Infernal Cry adds fire
//! damage and no other skill gains it.

use serde_json::{Value, json};

use crate::common::builders::{
    DUAL_MACE_ITEMS, eval_fixture, mod_json, num, tree_and_constants, weapon_base,
};
use crate::common::{eval_build_with_gems, skill_def, skill_with_stat_map};

const MACE_ITEMS: &str = r#"<Items activeItemSet="1">
    <Item id="1">Rarity: NORMAL
Test Mace
</Item>
    <ItemSet id="1"><Slot name="Weapon 1" itemId="1"/></ItemSet>
</Items>"#;

fn map_of(name: &str) -> Value {
    json!({
        "mods": [mod_json(name, "BASE", &Value::Null, &json!([]))],
        "groups": [], "div": null, "mult": null, "value": null, "base": null, "skill_flag": null
    })
}

fn infernal_cry() -> Value {
    let mut skill = skill_with_stat_map(
        "Infernal Cry",
        Some(0.8),
        &["Warcry", "Cooldown", "Duration"],
        &[],
        &json!([
            { "key": "power_per", "value": 5.0 },
            { "key": "power_cap", "value": 20.0 },
            { "key": "extra_fire", "value": 40.0 }
        ]),
        &json!({
            "power_per": map_of("WarcryPowerPer"),
            "power_cap": map_of("WarcryPowerCap"),
            "extra_fire": map_of("InfernalExtraFireDamageMultiplier")
        }),
    );
    skill["levels"][0]["stored_uses"] = json!(1);
    skill
}

fn hit_skill(types: &[&str], flags: &[&str]) -> Value {
    skill_with_stat_map("Hit", Some(1.0), types, flags, &json!([]), &json!({}))
}

fn evaluate(
    skill: &Value,
    cry: &Value,
    cry_enabled: bool,
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let bases = json!([weapon_base(
        "Test Mace",
        "One Hand Mace",
        100.0,
        5.0,
        1.0,
        None
    )]);
    evaluate_with(skill, cry, cry_enabled, (&bases, MACE_ITEMS))
}

fn evaluate_with(
    skill: &Value,
    cry: &Value,
    cry_enabled: bool,
    (bases, items): (&Value, &str),
) -> Result<pob_poe2::calc::CalcOutput, String> {
    let (tree, constants) = tree_and_constants(&[])?;
    let cry_id = cry["id"].as_str().unwrap_or_default();
    let skills_xml = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Hit" skillId="Hit" level="1" enabled="true"/></Skill>
<Skill enabled="true"><Gem nameSpec="{cry_id}" skillId="{cry_id}" level="1" enabled="{cry_enabled}"/></Skill>"#
    );
    let empty = json!([]);
    eval_fixture(
        &tree,
        &constants,
        (&empty, bases, &json!([skill, cry])),
        items,
        &skills_xml,
        r#"<Input name="enemyIsBoss" string="Boss"/>"#,
    )
}

fn average_hit(skill: &Value, cry_enabled: bool) -> Result<f64, String> {
    let out = evaluate(skill, &infernal_cry(), cry_enabled)?;
    out.number("MainHand.AverageHit")
        .or_else(|| out.number("AverageHit"))
        .ok_or_else(|| "missing average hit".to_owned())
}

#[test]
fn melee_attack_gains_fire_damage_by_infernal_cry_uptime() -> Result<(), String> {
    let skill = hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]);
    let out = evaluate(&skill, &infernal_cry(), true)?;
    assert_eq!(num(&out, "InfernalCryUptimeRatio")?, 100.0);
    // 100% uptime of 40% of the physical damage gained as fire.
    let ratio = num(&out, "MainHand.AverageHit")? / average_hit(&skill, false)?;
    assert!(ratio > 1.3, "ratio {ratio}");
    Ok(())
}

#[test]
fn spells_and_ranged_attacks_gain_no_fire_damage() -> Result<(), String> {
    let spell = hit_skill(&["Spell", "Damage"], &["spell", "hit"]);
    let ranged = hit_skill(
        &["Attack", "RangedAttack"],
        &["attack", "hit", "projectile"],
    );
    for (skill, key) in [(spell, "AverageHit"), (ranged, "MainHand.AverageHit")] {
        let out = evaluate(&skill, &infernal_cry(), true)?;
        assert_eq!(num(&out, key)?, average_hit(&skill, false)?);
        assert!(num(&out, "InfernalCryUptimeRatio").is_err());
    }
    Ok(())
}

#[test]
fn disabled_infernal_cry_contributes_nothing() -> Result<(), String> {
    let out = evaluate(
        &hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]),
        &infernal_cry(),
        false,
    )?;
    assert!(num(&out, "InfernalCryUptimeRatio").is_err());
    assert_eq!(num(&out, "ExertedAttackUptimeRatio")?, 0.0);
    Ok(())
}

fn ancestral_cry() -> Value {
    let mut skill = skill_with_stat_map(
        "Ancestral Cry",
        Some(0.8),
        &["Warcry", "Cooldown", "Duration"],
        &[],
        &json!([]),
        &json!({}),
    );
    skill["levels"][0]["stored_uses"] = json!(1);
    skill
}

#[test]
fn ancestral_cry_outputs_apply_to_single_target_melee_attacks_only() -> Result<(), String> {
    let cry = ancestral_cry();
    let hit = |types| evaluate(&hit_skill(types, &["attack", "hit", "melee"]), &cry, true);
    let single = hit(&["Attack", "Melee", "MeleeSingleTarget"])?;
    assert_eq!(num(&single, "AncestralUpTimeRatio")?, 0.0);
    assert!(num(&single, "AncestralCryCastTime")? > 0.0);
    let area = hit(&["Attack", "Melee"])?;
    assert!(num(&area, "AncestralCryCastTime").is_err());
    Ok(())
}

#[test]
fn green_support_speed_applies_only_during_the_warcrys_offense_pass() -> Result<(), String> {
    let hit = hit_skill(
        &["Attack", "Melee", "MeleeSingleTarget"],
        &["attack", "hit", "melee"],
    );
    let mut green = skill_def("Green", None, &[], &[], &json!([]));
    green["is_support"] = json!(true);
    green["color"] = json!("green");
    let gem = json!({
        "id": "G/Green", "name": "Green", "granted_effect_id": "Green",
        "is_support": true, "natural_max_level": 1,
        "req_str": 0, "req_dex": 100, "req_int": 0,
        "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": []
    });
    let mut ancestral = ancestral_cry();
    ancestral["stat_sets"][0]["base_flags"] = json!(["warcry"]);
    let skills = json!([hit, ancestral, green]);
    let hit = r#"<Skill enabled="true"><Gem skillId="Hit" enabled="true"/></Skill>"#;
    let cry = r#"<Skill enabled="true"><Gem skillId="Ancestral Cry" enabled="true"/>
        <Gem skillId="Green" enabled="true"/></Skill>"#;
    let config = r#"<Input name="customMods" string="31% increased Warcry Speed&#10;Skills have 6% increased Skill Speed per Connected Green Support Gem"/>"#;
    let eval = |groups: [&str; 2]| {
        eval_build_with_gems(
            &skills,
            &json!([gem]),
            &json!([]),
            "",
            &groups.concat(),
            config,
        )
    };
    let auxiliary = num(&eval([hit, cry])?, "AncestralCryCastTime")?;
    assert!((auxiliary - 0.8 / 1.31).abs() < 1e-9, "{auxiliary}");
    let selected = num(&eval([cry, hit])?, "Time")?;
    assert!((selected - 0.8 / 1.37).abs() < 1e-9, "{selected}");
    Ok(())
}

#[test]
fn warcry_speed_reads_tribute() -> Result<(), String> {
    let hit = hit_skill(
        &["Attack", "Melee", "MeleeSingleTarget"],
        &["attack", "hit", "melee"],
    );
    let config = r#"<Input name="customMods" string="+255 to Tribute&#10;4% increased Warcry Speed per 25 Tribute"/>"#;
    let out = eval_build_with_gems(
        &json!([hit, ancestral_cry()]),
        &json!([]),
        &json!([]),
        "",
        r#"<Skill enabled="true"><Gem skillId="Hit" enabled="true"/></Skill>
        <Skill enabled="true"><Gem skillId="Ancestral Cry" enabled="true"/></Skill>"#,
        config,
    )?;
    let time = num(&out, "AncestralCryCastTime")?;
    assert!((time - 0.8 / 1.4).abs() < 1e-9, "{time}");
    Ok(())
}

#[test]
fn uptime_uses_the_combined_dual_wield_attack_rate() -> Result<(), String> {
    let mut cry = infernal_cry();
    cry["levels"][0]["cooldown"] = json!(20.0);
    let bases = json!([
        weapon_base("Slow Mace", "One Hand Mace", 50.0, 50.0, 1.0, None),
        weapon_base("Fast Mace", "One Hand Mace", 50.0, 50.0, 3.0, None)
    ]);
    let skill = hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]);
    let out = evaluate_with(&skill, &cry, true, (&bases, DUAL_MACE_ITEMS))?;
    // The combined rate is the harmonic mean of the hands, not the rate of either hand.
    let speed = num(&out, "Speed")?;
    assert!((speed - 1.5).abs() < 1e-6, "speed {speed}");
    let cycle = num(&out, "InfernalCryCooldown")? + num(&out, "InfernalCryCastTime")?;
    let expected = num(&out, "InfernalEmpoweredCount")? / speed / cycle * 100.0;
    let uptime = num(&out, "InfernalCryUptimeRatio")?;
    assert!(uptime < 100.0, "uptime {uptime}");
    assert!((uptime - expected).abs() < 1e-6, "{uptime} vs {expected}");
    Ok(())
}

#[test]
fn empowered_uptime_override_applies_without_a_warcry() -> Result<(), String> {
    for flag in ["MaxEmpoweredUptimeRatio", "MaxBoostedUptimeRatio"] {
        let mut skill = hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]);
        skill["stat_sets"][0]["constant_stats"] = json!([{ "key": "always_exert", "value": 1.0 }]);
        skill["stat_sets"][0]["stat_map"] = json!({
            "always_exert": {
                "mods": [mod_json(flag, "FLAG", &Value::Null, &json!([]))],
                "groups": [], "div": null, "mult": null, "value": null, "base": null,
                "skill_flag": null
            }
        });
        let out = evaluate(&skill, &infernal_cry(), false)?;
        assert_eq!(num(&out, "ExertedAttackUptimeRatio")?, 100.0, "{flag}");
        assert!(num(&out, "InfernalCryUptimeRatio").is_err(), "{flag}");
    }
    Ok(())
}

#[test]
fn skills_that_no_warcry_exerts_gain_no_fire_damage() -> Result<(), String> {
    let exerted = hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]);
    let exerted_hit = num(
        &evaluate(&exerted, &infernal_cry(), true)?,
        "MainHand.AverageHit",
    )?;
    for kind in [
        "NeverExertable",
        "Triggered",
        "OtherThingUsesSkill",
        "Retaliation",
    ] {
        let skill = hit_skill(&["Attack", "Melee", kind], &["attack", "hit", "melee"]);
        let out = evaluate(&skill, &infernal_cry(), true)?;
        assert!(num(&out, "InfernalCryUptimeRatio").is_err(), "{kind}");
        assert_eq!(
            num(&out, "MainHand.AverageHit")?,
            average_hit(&skill, false)?,
            "{kind}"
        );
        assert!(num(&out, "MainHand.AverageHit")? < exerted_hit, "{kind}");
    }
    Ok(())
}

fn warcry_speed(base_mods: &[Value]) -> Result<f64, String> {
    let mut cry = skill_with_stat_map(
        "TestCry",
        Some(0.8),
        &["Warcry"],
        &["warcry"],
        &json!([]),
        &json!({}),
    );
    cry["stat_sets"][0]["base_mods"] = json!(base_mods);
    let config = r#"<Input name="customMods" string="20% increased Action Speed"/>"#;
    let out = crate::common::eval_simple(
        &json!([cry]),
        &crate::common::gem_slot("TestCry", false),
        config,
    )?;
    num(&out, "Speed")
}

#[test]
fn self_cast_warcry_speed_applies_action_speed_twice() -> Result<(), String> {
    let speed = warcry_speed(&[])?;
    assert!((speed - 1.2 * 1.2 / 0.8).abs() < 1e-9, "{speed}");
    let faster = warcry_speed(&[mod_json("WarcrySpeed", "INC", &json!(50.0), &json!([]))])?;
    assert!((faster - 1.5 * 1.2 * 1.2 / 0.8).abs() < 1e-9, "{faster}");
    Ok(())
}

#[test]
fn instant_warcry_speed_is_limited_by_the_server_tick_rate() -> Result<(), String> {
    let speed = warcry_speed(&[mod_json("InstantWarcry", "FLAG", &json!(true), &json!([]))])?;
    assert!((speed - 30.303_030_303_030_3).abs() < 1e-6, "{speed}");
    Ok(())
}
