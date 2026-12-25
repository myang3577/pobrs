//! Attacks that the enemy cannot evade (`skillData.cannotBeEvaded`).

use crate::common::builders::num;
use crate::common::{eval_build, gem_slot, skill_def};
use serde_json::{Value, json};

fn hit_chance(base_mods: &[Value]) -> Result<f64, String> {
    let mut skill = skill_def(
        "AttackTest",
        Some(1.0),
        &["Attack", "Melee"],
        &["attack", "melee"],
        &json!([]),
    );
    skill["stat_sets"][0]["base_mods"] = json!(base_mods);
    let out = eval_build(
        &json!([skill]),
        &json!([]),
        "",
        &gem_slot("AttackTest", false),
        r#"<Input name="enemyEvasion" number="5000"/>"#,
    )?;
    assert_eq!(num(&out, "HitChance")?, num(&out, "AccuracyHitChance")?);
    num(&out, "AccuracyHitChance")
}

#[test]
fn skill_that_cannot_be_evaded_always_hits() -> Result<(), String> {
    assert!(hit_chance(&[])? < 50.0);
    let always_hits = super::skill_data("cannotBeEvaded", &json!(true));
    assert_eq!(hit_chance(&[always_hits])?, 100.0);
    Ok(())
}

#[test]
fn parry_debuff_prevents_enemy_evasion_and_boosts_attack_damage() -> Result<(), String> {
    use crate::common::real_data::eval_real;

    let items = "<Items activeItemSet=\"1\">\
        <Item id=\"1\">Rarity: NORMAL\nHardwood Spear</Item>\
        <Item id=\"2\">Rarity: NORMAL\nLeather Buckler</Item>\
        <ItemSet id=\"1\">\
            <Slot name=\"Weapon 1\" itemId=\"1\"/>\
            <Slot name=\"Weapon 2\" itemId=\"2\"/>\
        </ItemSet></Items>";
    let skills = "<Skill mainActiveSkill=\"1\" enabled=\"true\">\
            <Gem nameSpec=\"Spear Stab\" skillId=\"MeleeSpearPlayer\" level=\"1\" enabled=\"true\"/>\
        </Skill>";

    let no_evasion = eval_real(
        "",
        items,
        skills,
        r#"<Input name="enemyEvasion" number="0"/>"#,
    )?;
    assert_eq!(num(&no_evasion, "HitChance")?, 100.0);
    let pre_parry = num(&no_evasion, "AverageDamage")?;
    assert!(pre_parry > 0.0);

    let with_evasion = eval_real(
        "",
        items,
        skills,
        r#"<Input name="enemyEvasion" number="5000"/>"#,
    )?;
    assert!(num(&with_evasion, "HitChance")? < 100.0);

    let parried = eval_real(
        "",
        items,
        skills,
        r#"<Input name="enemyEvasion" number="5000"/><Input name="parryActive" boolean="true"/>"#,
    )?;
    assert_eq!(num(&parried, "HitChance")?, 100.0);
    let post_parry = num(&parried, "AverageDamage")?;
    assert!(
        (post_parry - pre_parry * 1.5).abs() < 1e-4,
        "{pre_parry} -> {post_parry}"
    );
    Ok(())
}
