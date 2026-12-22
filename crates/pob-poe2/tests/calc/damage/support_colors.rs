//! Bonuses for the colors of the support gems of a skill (`CalcOffence.lua:979-1015`).

use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use super::NO_BOSS;
use crate::common::builders::num;
use crate::common::{eval_build_with_gems, fire_spell, skill_def};

fn support(id: &str, color: &str) -> Value {
    let mut skill = skill_def(id, None, &[], &[], &json!([]));
    skill["is_support"] = json!(true);
    skill["color"] = json!(color);
    skill
}

fn support_gem(id: &str, [str_req, dex_req, int_req]: [u32; 3]) -> Value {
    json!({
        "id": format!("G/{id}"), "name": id, "granted_effect_id": id, "is_support": true,
        "natural_max_level": 1, "req_str": str_req, "req_dex": dex_req, "req_int": int_req,
        "additional_granted_effect_ids": [], "secondary_granted_effect_id": null, "tags": []
    })
}

/// Calculates a fire spell with one red and two green support gems, one of which supports attacks.
fn eval(mods: &str) -> Result<CalcOutput, String> {
    let mut attack_support = support("Lime", "green");
    attack_support["require_skill_types"] = json!(["Attack"]);
    let skills = json!([
        fire_spell("Bolt", 100.0, 100.0),
        support("Red", "red"),
        support("Green", "green"),
        attack_support
    ]);
    let gems = json!([
        support_gem("Red", [100, 0, 0]),
        support_gem("Green", [0, 100, 0]),
        support_gem("Lime", [0, 100, 0])
    ]);
    let group: String = ["Bolt", "Red", "Green", "Lime"]
        .map(|id| format!(r#"<Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true"/>"#))
        .concat();
    let config = format!(r#"{NO_BOSS}<Input name="customMods" string="{mods}"/>"#);
    eval_build_with_gems(
        &skills,
        &gems,
        &json!([]),
        "",
        &format!(r#"<Skill mainActiveSkill="1" enabled="true">{group}</Skill>"#),
        &config,
    )
}

#[test]
fn each_support_gem_of_a_color_gives_its_bonus() -> Result<(), String> {
    let out = eval("Skills deal 10% increased Damage per Connected Red Support Gem")?;
    assert_eq!(num(&out, "AverageHit")?, 110.0);
    let out = eval("Skills have 10% increased Skill Speed per Connected Green Support Gem")?;
    assert_eq!(num(&out, "Speed")?, 1.2);
    assert_eq!(num(&out, "AverageHit")?, 100.0);
    Ok(())
}

#[test]
fn socketed_support_color_counts_read_exported_skill_color() -> Result<(), String> {
    // Support gem has req_str = 100, but its exported skill color is changed between blue and red.
    let run = |color: &str, line: &str| -> Result<f64, String> {
        let skills = json!([fire_spell("Bolt", 100.0, 100.0), support("Sup", color)]);
        let gems = json!([support_gem("Sup", [100, 0, 0])]);
        let group = r#"<Skill mainActiveSkill="1" enabled="true">
            <Gem nameSpec="Bolt" skillId="Bolt" level="1" enabled="true"/>
            <Gem nameSpec="Sup" skillId="Sup" level="1" enabled="true"/>
        </Skill>"#;
        let config = format!(r#"{NO_BOSS}<Input name="customMods" string="{line}"/>"#);
        let out = eval_build_with_gems(&skills, &gems, &json!([]), "", group, &config)?;
        num(&out, "AverageHit")
    };
    let socketed = "20% increased Damage per Socketed Blue Support Gem";
    assert_eq!(run("blue", socketed)?, 120.0);
    assert_eq!(run("red", socketed)?, 100.0);

    let connected = "Skills deal 10% increased Damage per Connected Red Support Gem";
    assert_eq!(run("blue", connected)?, 100.0);
    assert_eq!(run("red", connected)?, 110.0);
    Ok(())
}
