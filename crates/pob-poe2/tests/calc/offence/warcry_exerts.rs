//! Warcries exert melee attacks only. Infernal Cry adds fire damage and no other skill gains it.

use serde_json::{Value, json};

use crate::common::builders::{eval_fixture, mod_json, num, tree_and_constants, weapon_base};
use crate::common::skill_with_stat_map;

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
    let (tree, constants) = tree_and_constants(&[])?;
    let bases = json!([weapon_base(
        "Test Mace",
        "One Hand Mace",
        100.0,
        5.0,
        1.0,
        None
    )]);
    let cry_id = cry["id"].as_str().unwrap_or_default();
    let skills_xml = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Hit" skillId="Hit" level="1" enabled="true"/></Skill>
<Skill enabled="true"><Gem nameSpec="{cry_id}" skillId="{cry_id}" level="1" enabled="{cry_enabled}"/></Skill>"#
    );
    let empty = json!([]);
    eval_fixture(
        &tree,
        &constants,
        (&empty, &bases, &json!([skill, cry])),
        MACE_ITEMS,
        &skills_xml,
        r#"<Input name="enemyIsBoss" string="Boss"/>"#,
    )
}

fn average_hit(skill: &Value, cry_enabled: bool) -> Result<f64, String> {
    num(
        &evaluate(skill, &infernal_cry(), cry_enabled)?,
        "AverageHit",
    )
}

#[test]
fn melee_attack_gains_fire_damage_by_infernal_cry_uptime() -> Result<(), String> {
    let skill = hit_skill(&["Attack", "Melee"], &["attack", "hit", "melee"]);
    let out = evaluate(&skill, &infernal_cry(), true)?;
    assert_eq!(num(&out, "InfernalCryUptimeRatio")?, 100.0);
    // 100% uptime of 40% of the physical damage gained as fire.
    let ratio = num(&out, "AverageHit")? / average_hit(&skill, false)?;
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
    for skill in [spell, ranged] {
        let out = evaluate(&skill, &infernal_cry(), true)?;
        assert_eq!(num(&out, "AverageHit")?, average_hit(&skill, false)?);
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
