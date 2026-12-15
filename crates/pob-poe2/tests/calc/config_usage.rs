//! The use of the config options by a build.

use serde_json::{Value, json};

use crate::common::builders::mod_json;
use crate::common::{config_usage, gem_slot, skill_with_stat_map};

/// The defaults of the enemy options `names` with the XML `inputs`.
fn defaults<const N: usize>(inputs: &str, names: [&str; N]) -> Result<[Option<f64>; N], String> {
    let usage = config_usage(&json!({}), "", inputs)?;
    Ok(names.map(|name| usage.enemy_defaults.get(name).copied()))
}

fn tier(name: &str) -> String {
    format!(r#"<Input name="enemyIsBoss" string="{name}"/>"#)
}

#[test]
fn the_boss_tier_sets_the_defaults_of_the_enemy_options() -> Result<(), String> {
    let names = [
        "enemyLevel",
        "enemyFireResist",
        "enemySpeed",
        "enemyFirePen",
    ];
    assert_eq!(
        defaults("", names)?,
        [Some(82.0), Some(50.0), Some(700.0), Some(3.0)]
    );
    assert_eq!(
        defaults(&tier("Boss"), names)?,
        [Some(1.0), Some(30.0), Some(700.0), Some(0.0)]
    );
    assert_eq!(defaults(&tier("None"), ["enemyFireResist"])?, [Some(0.0)]);
    let [uber_fire, uber_chaos] = defaults(&tier("Uber"), ["enemyFireDamage", "enemyChaosDamage"])?
        .map(Option::unwrap_or_default);
    assert!(uber_fire > 0.0);
    assert_eq!(uber_chaos, (uber_fire / 4.0).round());
    Ok(())
}

#[test]
fn a_boss_skill_sets_the_defaults_and_an_input_does_not() -> Result<(), String> {
    let inputs = r#"<Input name="presetBossSkills" string="Sirus Meteor"/>
        <Input name="enemyDamageRollRange" number="0"/>
        <Input name="enemyFireResist" number="10"/>
        <Input name="enemyColdPen" number="20"/>"#;
    let names = ["enemyPhysicalDamage", "enemyFireResist", "enemyColdPen"];
    // The level table gives 100 base damage.
    assert_eq!(
        defaults(inputs, names)?,
        [Some(2818.0), Some(50.0), Some(0.0)]
    );
    Ok(())
}

#[test]
fn every_active_skill_shows_its_options() -> Result<(), String> {
    let skill = |id: &str, condition: &str| {
        let tags = json!([{ "type": "Condition", "var": condition }]);
        let modifier = mod_json("Damage", "INC", &Value::Null, &tags);
        skill_with_stat_map(
            id,
            Some(1.0),
            &["Spell"],
            &["spell"],
            &json!([{ "key": "damage", "value": 10.0 }]),
            &json!({ "damage": { "mods": [modifier], "groups": [], "div": null, "mult": null,
                "value": null, "base": null, "skill_flag": null } }),
        )
    };
    let rule = |condition: &str| {
        json!({ "id": condition, "name": condition, "label": condition, "kind": "check",
            "choices": [], "default": null, "placeholder": null, "tooltip": null,
            "visibility": [{ "kind": "ifCond", "values": [condition] }], "implies": [],
            "hide_if_invalid": false, "show_all": "everywhere", "zero_applies": false,
            "has_apply": true, "effects": [] })
    };
    let options: Vec<Value> = ["OnFire", "Asleep", "Absent"].map(rule).into();
    let data = json!({
        "skills": [skill("First", "OnFire"), skill("Second", "Asleep")],
        "config_options": [{ "name": "Section", "headings": [], "options": options }]
    });
    let groups = format!("{}{}", gem_slot("First", false), gem_slot("Second", false));
    let usage = config_usage(&data, &groups, "")?;
    assert_eq!(usage.visible_options, ["OnFire", "Asleep"]);
    Ok(())
}
