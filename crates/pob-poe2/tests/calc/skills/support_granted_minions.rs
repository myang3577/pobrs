//! Minions that the skills granted by supports summon count in Full DPS (`Calcs.lua:362-373`).

use crate::common::builders::num;
use crate::common::{
    eval_build_with_data, fire_spell, minion_entry, skill_def, skill_with_stat_map,
};
use serde_json::{Value, json};

/// A spell, a support that grants a minion skill to it, and the minion with its attack. The
/// minion skill gives `increased_damage` to the minion and converts its damage to lightning.
fn minion_data(increased_damage: f64) -> Value {
    let mut support = skill_def("SupportLivingTest", None, &[], &[], &json!([]));
    support["is_support"] = json!(true);
    support["require_skill_types"] = json!(["Spell"]);
    let mut summon = skill_with_stat_map(
        "TriggeredLivingTest",
        Some(1.0),
        &[
            "SkillGrantedBySupport",
            "Triggered",
            "Minion",
            "CreatesMinion",
        ],
        &[],
        &json!([
            { "key": "minion_damage", "value": increased_damage },
            { "key": "minion_convert", "value": 100.0 }
        ]),
        &json!({
            "minion_damage": minion_entry("Damage", "INC"),
            "minion_convert": minion_entry("PhysicalDamageConvertToLightning", "BASE")
        }),
    );
    summon["minion_list"] = json!(["TestZapper"]);
    let zap = skill_def(
        "TestZap",
        Some(1.0),
        &["Attack", "Lightning"],
        &["attack", "hit"],
        &json!([]),
    );
    let gems = json!([{
        "id": "G/SupportLivingTest", "name": "SupportLivingTest",
        "granted_effect_id": "SupportLivingTest", "is_support": true,
        "natural_max_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
        "additional_granted_effect_ids": ["TriggeredLivingTest"],
        "secondary_granted_effect_id": null, "tags": []
    }]);
    json!({
        "skills": [fire_spell("CastTest", 10.0, 10.0), support, summon, zap],
        "gems": gems,
        "minions": { "TestZapper": {
            "name": "Test Zapper", "life": 1.0, "damage": 1.0, "damage_spread": 0.5,
            "attack_time": 1.0, "base_damage_ignores_attack_speed": true,
            "skill_list": ["TestZap"]
        } }
    })
}

fn full_dps(supported: bool, increased_damage: f64) -> Result<f64, String> {
    let support = if supported {
        r#"<Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/>"#
    } else {
        ""
    };
    let slots = format!(
        r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>{support}</Skill>"#
    );
    num(
        &eval_build_with_data(&minion_data(increased_damage), "", &slots, "")?,
        "FullDPS",
    )
}

#[test]
fn support_granted_minion_attacks_add_to_full_dps() -> Result<(), String> {
    let spell_dps = full_dps(false, 0.0)?;
    let minion_dps = full_dps(true, 0.0)? - spell_dps;
    assert!(minion_dps > 0.0, "{minion_dps}");
    // The `MinionModifier` of the granted skill scales the lightning hits of the minion.
    let increased = full_dps(true, 100.0)? - spell_dps;
    assert!(
        (increased - minion_dps * 2.0).abs() < 1e-9,
        "{increased} {minion_dps}"
    );
    Ok(())
}
