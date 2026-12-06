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

#[test]
fn support_granted_minion_scales_with_count_and_deduplicates_multi_active_groups()
-> Result<(), String> {
    let mut data = minion_data(0.0);
    if let Some(skills) = data["skills"].as_array_mut() {
        skills.push(fire_spell("CastTestTwo", 20.0, 20.0));
    }
    let single_spell = full_dps(false, 0.0)?;
    let one_minion = full_dps(true, 0.0)? - single_spell;

    // `count="3"` on the granting support multiplies the minion's DPS contribution by 3x.
    let count_slots = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
        <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" count="3" enabled="true"/>
    </Skill>"#;
    let count_three = num(
        &eval_build_with_data(&data, "", count_slots, "")?,
        "FullDPS",
    )? - single_spell;
    assert!(
        (count_three - one_minion * 3.0).abs() < 1e-9,
        "{count_three} {one_minion}"
    );

    // A multi-active socket group counts the support-granted minion once per support gem instance.
    let two_spells_only = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
        <Gem nameSpec="CastTestTwo" skillId="CastTestTwo" level="1" enabled="true"/>
    </Skill>"#;
    let two_spells_with_support = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
        <Gem nameSpec="CastTestTwo" skillId="CastTestTwo" level="1" enabled="true"/>
        <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/>
    </Skill>"#;
    let base_two = num(
        &eval_build_with_data(&data, "", two_spells_only, "")?,
        "FullDPS",
    )?;
    let with_one_support = num(
        &eval_build_with_data(&data, "", two_spells_with_support, "")?,
        "FullDPS",
    )?;
    assert!(
        ((with_one_support - base_two) - one_minion).abs() < 1e-9,
        "added={} expected={one_minion}",
        with_one_support - base_two
    );
    Ok(())
}

#[test]
fn linked_supports_global_minion_buffs_and_minion_cull_apply_to_full_dps() -> Result<(), String> {
    let mut data = minion_data(0.0);
    // Support targeting only the minion's `Attack` + `Lightning` skill (`TestZap`), not `CastTest`.
    let mut attack_sup = skill_with_stat_map(
        "SupportMinionAttackBoost",
        None,
        &[],
        &[],
        &json!([
            { "key": "atk_more", "value": 100.0 },
            { "key": "cull_pct", "value": 20.0 }
        ]),
        &json!({
            "atk_more": crate::common::map_entry("Damage", "MORE", None, 0),
            "cull_pct": crate::common::map_entry("CullPercent", "OVERRIDE", None, 0)
        }),
    );
    attack_sup["is_support"] = json!(true);
    attack_sup["require_skill_types"] = json!(["Attack"]);
    // Global buff skill granting a `MinionModifier` (like Sacrifice's
    // `sacrifice_minion_life_granted_+%`).
    let mut buff = skill_with_stat_map(
        "MinionBuffTest",
        Some(0.0),
        &["Buff"],
        &[],
        &json!([{ "key": "buff_minion_dmg", "value": 100.0 }]),
        &json!({ "buff_minion_dmg": minion_entry("Damage", "INC") }),
    );
    buff["stat_sets"][0]["stat_map"]["buff_minion_dmg"]["mods"][0]["tags"] =
        json!([{ "type": "GlobalEffect", "effectType": "Buff" }]);
    if let Some(skills) = data["skills"].as_array_mut() {
        skills.push(attack_sup);
        skills.push(buff);
    }

    let spell_dps = full_dps(false, 0.0)?;
    let plain_minion = full_dps(true, 0.0)? - spell_dps;

    // Adding the `Attack` support doubles minion hits and merges its 20% cull (1.25x FullDPS).
    let supported_slots = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
        <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/>
        <Gem nameSpec="SupportMinionAttackBoost" skillId="SupportMinionAttackBoost" level="1" enabled="true"/>
    </Skill>"#;
    let supported_full = num(
        &eval_build_with_data(&data, "", supported_slots, "")?,
        "FullDPS",
    )?;
    let expected_supported = (spell_dps + plain_minion * 2.0) * (1.0 / 0.8);
    assert!(
        (supported_full - expected_supported).abs() < 1e-6,
        "{supported_full} {expected_supported}"
    );

    // Adding the global `MinionModifier` buff doubles the minion's damage across socket groups.
    let buffed_slots = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
        <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/>
    </Skill>
    <Skill mainActiveSkill="1" enabled="true">
        <Gem nameSpec="MinionBuffTest" skillId="MinionBuffTest" level="1" enabled="true"/>
    </Skill>"#;
    let buffed_minion = num(
        &eval_build_with_data(&data, "", buffed_slots, "")?,
        "FullDPS",
    )? - spell_dps;
    assert!(
        (buffed_minion - plain_minion * 2.0).abs() < 1e-6,
        "{buffed_minion} {plain_minion}"
    );
    Ok(())
}
