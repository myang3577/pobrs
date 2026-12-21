//! Companions that take a part of each hit before the player (`TotalCompanionLife`).

use crate::common::builders::num;
use crate::common::{
    calcs_output, eval_build_with_data, map_entry, minion_entry, skill_def, skill_with_stat_map,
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

/// A test minion with `life` times the life of the minion life table.
fn test_minion(name: &str, life: f64) -> Value {
    json!({ "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "damage_spread": 0, "base_damage_ignores_attack_speed": false, "hostile": false, "skill_list": ["WolfBite"], "name": name, "life": life, "damage": 1.0, "attack_time": 1.0 })
}

/// Two companion skills and a Loyalty support that gives its companion 10% of the hits as
/// `SkillData` (`support_loyalty_parent_damage_takes_%_from_companion_life`).
fn loyalty_data() -> Value {
    let companion = |id: &str, minion: &str| {
        let mut skill = skill_def(
            id,
            Some(1.0),
            &["Companion", "CreatesCompanion", "Minion"],
            &[],
            &json!([]),
        );
        skill["minion_list"] = json!([minion]);
        skill
    };
    let mut loyalty = skill_with_stat_map(
        "SupportLoyaltyTest",
        None,
        &[],
        &[],
        &json!([{ "key": "loyalty", "value": 10.0 }]),
        &json!({ "loyalty": map_entry("SkillData", "LIST", Some("loyaltyRedirect"), 0) }),
    );
    loyalty["is_support"] = json!(true);
    loyalty["require_skill_types"] = json!(["Companion"]);
    json!({
        "skills": [
            companion("WolfTest", "TestWolf"),
            companion("BoarTest", "TestBoar"),
            loyalty,
            skill_def("WolfBite", Some(1.0), &["Attack"], &[], &json!([]))
        ],
        "minions": { "TestWolf": test_minion("Test Wolf", 2.0), "TestBoar": test_minion("Test Boar", 3.0) }
    })
}

/// Groups of the wolf and the boar companions, each with Loyalty when the flag is set.
fn loyalty_groups(wolf: bool, boar: bool) -> String {
    let group = |id: &str, supported: bool| {
        let loyalty = format!(
            r#"<Gem nameSpec="SupportLoyaltyTest" skillId="SupportLoyaltyTest" level="1" enabled="{supported}"/>"#
        );
        format!(
            r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/>{loyalty}</Skill>"#
        )
    };
    format!("{}{}", group("WolfTest", wolf), group("BoarTest", boar))
}

/// Upstream `TestDefence_spec.lua`: "shares Loyalty's redirect across supported companions".
#[test]
fn loyalty_shares_one_redirect_across_supported_companions() -> Result<(), String> {
    let data = loyalty_data();
    // Minion level 1 has 100 life: the wolf has 200 and the boar 300.
    let wolf_only = eval_build_with_data(&data, "", &loyalty_groups(true, false), "")?;
    assert_eq!(num(&wolf_only, "CompanionAllyDamageMitigation")?, 10.0);
    assert_eq!(num(&wolf_only, "TotalCompanionLife")?, 200.0);

    let both = eval_build_with_data(&data, "", &loyalty_groups(true, true), "")?;
    assert_eq!(num(&both, "CompanionAllyDamageMitigation")?, 10.0);
    assert_eq!(num(&both, "TotalCompanionLife")?, 500.0);

    assert!(
        eval_build_with_data(&data, "", &loyalty_groups(false, false), "")?
            .number("TotalCompanionLife")
            .is_none()
    );
    Ok(())
}

/// A global share adds the companions without Loyalty, weighted by the part of the share that
/// is not from Loyalty: 200 + 300 x (1 - 10 / 15).
#[test]
fn global_companion_share_weights_the_companions_without_loyalty() -> Result<(), String> {
    let global = r#"<Input name="customMods" string="5% of Damage from Hits is taken from your Damageable Companion's Life before you"/>"#;
    let out = calcs_output(&loyalty_data(), "", &loyalty_groups(true, false), global)?;
    assert_eq!(num(&out, "CompanionAllyDamageMitigation")?, 15.0);
    let life = num(&out, "TotalCompanionLife")?;
    assert!((life - 300.0).abs() < 1e-9, "{life}");
    let lines = out
        .breakdowns
        .as_ref()
        .map(|b| b.lines_of("TotalCompanionLife").to_vec());
    assert_eq!(
        lines,
        Some(vec![
            "200 ^8(Test Wolf)".to_owned(),
            "300 x 33.3% = 100.0 ^8(Test Boar)".to_owned(),
        ])
    );
    Ok(())
}
