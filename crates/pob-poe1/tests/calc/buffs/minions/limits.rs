//! Minion limits that the player's skills report (`CalcPerform.lua:1476-1500`).

use crate::calc::fixtures::START_NODE;
use crate::{Node, TestResult};

/// Herald of Purity, whose minion has the limit `ActiveSentinelOfPurityLimit`, and two supports
/// that trigger spells.
fn herald_of_purity_bundle()
-> Result<pob_data_gen::game_data::GameDataBundle, Box<dyn std::error::Error>> {
    use crate::calc::fixtures::{SkillSpec, with_skills};

    let trigger = |id| SkillSpec {
        add: &["Triggered"],
        ..SkillSpec::support(id, &["Spell"], "unused_stat", [0.0, 0.0], "Unused", "BASE")
    };
    let bundle = with_skills(&[
        SkillSpec {
            types: &["Spell", "Herald", "CreatesSentinelMinion"],
            ..SkillSpec::spell(
                "HeraldOfPurity",
                "base_number_of_champions_of_light_allowed",
                [4.0, 4.0],
                "ActiveSentinelOfPurityLimit",
            )
        },
        trigger("TriggerA"),
        trigger("TriggerB"),
    ])?;
    let mut value = serde_json::to_value(bundle)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    for skill in skills
        .iter_mut()
        .filter(|skill| skill["id"] == "HeraldOfPurity")
    {
        skill["minion_list"] = serde_json::json!(["Sentinel"]);
    }
    value["minions"]["Sentinel"] = serde_json::json!({
        "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0,
        "base_damage_ignores_attack_speed": false, "hostile": false, "monster_tags": [],
        "name": "Sentinel of Purity", "life": 1.0, "damage": 1.0, "damage_spread": 0.0,
        "attack_time": 1.0, "skill_list": [], "mod_list": [],
        "limit": "ActiveSentinelOfPurityLimit"
    });
    Ok(serde_json::from_value(value)?)
}

#[test]
fn a_skill_with_two_triggers_summons_no_minions() -> TestResult {
    use crate::calc::fixtures::{eval, group};

    let bundle = herald_of_purity_bundle()?;
    let key = "ActiveSentinelOfPurityLimit";
    let one = group(&["HeraldOfPurity", "TriggerA"]);
    assert_eq!(eval(&bundle, &one, &[START_NODE], &[])?.stat(key), 4.0);
    // Upstream disables the skill and counts only enabled skills (`CalcPerform.lua:1478`).
    let two = group(&["HeraldOfPurity", "TriggerA", "TriggerB"]);
    let out = eval(&bundle, &two, &[START_NODE], &[])?;
    assert!(!out.stats.contains_key(key));
    Ok(())
}

#[test]
fn enabled_herald_of_purity_reports_its_sentinel_limit() -> TestResult {
    use crate::calc::fixtures::{eval, group};

    let bundle = herald_of_purity_bundle()?;
    let enabled = group(&["HeraldOfPurity"]);
    let disabled = enabled.replacen("enabled=\"true\"", "enabled=\"false\"", 1);
    let key = "ActiveSentinelOfPurityLimit";
    assert_eq!(eval(&bundle, &enabled, &[START_NODE], &[])?.stat(key), 4.0);
    // Upstream creates the skills of the main group also when it is disabled
    // (`CalcSetup.lua:1826`): a disabled main Herald of Purity reports the limit 4, another
    // disabled group none.
    assert_eq!(eval(&bundle, &disabled, &[START_NODE], &[])?.stat(key), 4.0);
    let after_main = format!("<Skill enabled=\"true\" slot=\"\"/>{disabled}");
    assert!(
        !eval(&bundle, &after_main, &[START_NODE], &[])?
            .stats
            .contains_key(key)
    );
    Ok(())
}

#[test]
fn sentinel_limit_scales_with_inc_more_and_feeds_per_stat() -> TestResult {
    use crate::calc::fixtures::{eval, group};

    let bundle = herald_of_purity_bundle()?;
    let enabled = group(&["HeraldOfPurity"]);
    // 4 base * (1 + 50% INC) * 2.0 MORE = 12 sentinels; +10 Armour per sentinel = +120 Armour.
    let node = Node(
        2,
        "Purity Scaling",
        "notable",
        &[
            "50% increased Maximum number of Sentinels of Purity",
            "100% more Maximum number of Sentinels of Purity",
            "+10 to Armour per Summoned Sentinel of Purity",
        ],
    );
    let out = eval(&bundle, &enabled, &[START_NODE, node], &[])?;
    assert_eq!(out.stat("ActiveSentinelOfPurityLimit"), 12.0);
    assert_eq!(out.stat("Armour"), 120.0);
    Ok(())
}
