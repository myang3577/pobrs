//! Companions that take a part of each hit before the player (`TotalCompanionLife`).

use crate::common::builders::num;
use crate::common::{
    eval_build_with_data, map_entry, minion_entry, skill_def, skill_with_stat_map,
};
use serde_json::{Value, json};

/// A companion skill and a support that makes the companion take 10% of hits before the player
/// and gives it 30% less life.
fn companion_data() -> Value {
    let mut wolf = skill_def(
        "WolfTest",
        Some(1.0),
        &["Companion", "CreatesCompanion", "Minion"],
        &[],
        &json!([]),
    );
    wolf["minion_list"] = json!(["TestWolf"]);
    let mut support = skill_with_stat_map(
        "SupportRequitalTest",
        None,
        &[],
        &[],
        &json!([
            { "key": "companion_taken", "value": 10.0 },
            { "key": "companion_life", "value": -30.0 }
        ]),
        &json!({
            "companion_taken": map_entry("TakenFromCompanionBeforeYou", "BASE", None, 0),
            "companion_life": minion_entry("Life", "MORE")
        }),
    );
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["Companion"]);
    // The player gets the damage share as a buff of the companion skill.
    support["stat_sets"][0]["stat_map"]["companion_taken"]["mods"][0]["tags"] =
        json!([{ "type": "GlobalEffect", "effectType": "Buff" }]);
    json!({
        "skills": [wolf, support, skill_def("WolfBite", Some(1.0), &["Attack"], &[], &json!([]))],
        "minions": { "TestWolf": { "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "skill_list": ["WolfBite"], "name": "Test Wolf", "life": 2.0, "damage": 1.0, "attack_time": 1.0 } }
    })
}

fn companion_build(supported: bool) -> Result<pob_poe2::calc::CalcOutput, String> {
    let support = if supported {
        r#"<Gem nameSpec="SupportRequitalTest" skillId="SupportRequitalTest" level="1" enabled="true"/>"#
    } else {
        ""
    };
    let slots = format!(
        r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="WolfTest" skillId="WolfTest" level="1" enabled="true"/>{support}</Skill>"#
    );
    eval_build_with_data(&companion_data(), "", &slots, "")
}

#[test]
fn companion_life_uses_the_minion_life_table_and_linked_minion_modifiers() -> Result<(), String> {
    let out = companion_build(true)?;
    // Minion level 1: 100 life from the table, 2.0 life multiplier, and 30% less life.
    assert_eq!(num(&out, "TotalCompanionLife")?, 140.0);
    assert_eq!(num(&out, "CompanionAllyDamageMitigation")?, 10.0);
    assert!(
        companion_build(false)?
            .number("TotalCompanionLife")
            .is_none()
    );
    Ok(())
}

#[test]
fn companion_takes_its_share_of_hits_while_its_life_lasts() -> Result<(), String> {
    let base = companion_build(false)?;
    let out = companion_build(true)?;
    let pool = num(&base, "PhysicalTotalHitPool")?;
    // The companion protects up to 140 / 10% x 90% = 1260 of the player pool.
    assert!(pool < 1260.0, "{pool}");
    let expected = pool / 0.9;
    let hit_pool = num(&out, "PhysicalTotalHitPool")?;
    assert!((hit_pool - expected).abs() < 1e-9, "{hit_pool} {expected}");
    assert!(num(&out, "PhysicalMaximumHitTaken")? > num(&base, "PhysicalMaximumHitTaken")?);
    assert!(num(&out, "TotalNumberOfHits")? > num(&base, "TotalNumberOfHits")?);
    assert!(num(&out, "TotalEHP")? > num(&base, "TotalEHP")?);
    Ok(())
}

#[test]
fn companion_absorbed_damage_is_excluded_from_player_recoup() -> Result<(), String> {
    let recoup_cfg = r#"<Input name="customMods" string="20% of Damage taken Recouped as Life"/>"#;
    let slots = |supported: bool| {
        let support = if supported {
            r#"<Gem nameSpec="SupportRequitalTest" skillId="SupportRequitalTest" level="1" enabled="true"/>"#
        } else {
            ""
        };
        format!(
            r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="WolfTest" skillId="WolfTest" level="1" enabled="true"/>{support}</Skill>"#
        )
    };
    let base = eval_build_with_data(&companion_data(), "", &slots(false), recoup_cfg)?;
    let with_companion = eval_build_with_data(&companion_data(), "", &slots(true), recoup_cfg)?;
    // On a single lethal hit, the companion absorbs 10% before the player, so player recoupable
    // damage is 90% of the unshielded hit (`CalcDefence.lua:542-553`).
    let base_recoupable = num(&base, "PhysicalRecoupableDamageTaken")?;
    let companion_recoupable = num(&with_companion, "PhysicalRecoupableDamageTaken")?;
    assert!(
        (companion_recoupable - base_recoupable * 0.9).abs() < 1e-6,
        "base={base_recoupable} companion={companion_recoupable}"
    );
    // Across all damage types, the companion absorbs its full 140 life pool before dying, so
    // 20% life recoup drops by exactly 140 * 0.2 = 28.
    let base_recovery = num(&base, "TotalLifeRecoupRecovery")?;
    let companion_recovery = num(&with_companion, "TotalLifeRecoupRecovery")?;
    let companion_life = num(&with_companion, "TotalCompanionLife")?;
    assert!(
        ((base_recovery - companion_recovery) - companion_life * 0.2).abs() < 1e-6,
        "base={base_recovery} companion={companion_recovery} life={companion_life}"
    );
    Ok(())
}
