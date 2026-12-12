//! Minions that the skills granted by supports summon count in Full DPS (`Calcs.lua:362-373`).

use crate::common::builders::num;
use crate::common::{
    eval_build_with_data, fire_spell, minion_entry, skill_def, skill_with_stat_map,
};
use serde_json::{Value, json};

/// A spell, a support that grants a minion skill to it, and the minion with its attack. The
/// minion skill gives `increased_damage` to the minion and converts its damage to lightning.
pub(crate) fn minion_data(increased_damage: f64) -> Value {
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
    summon["minion_skill_types"] = json!(["Attack", "Melee"]);
    let zap = skill_def(
        "TestZap",
        Some(1.0),
        &["Attack", "Melee", "Lightning"],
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
            "fire_resist": 0, "cold_resist": 0, "lightning_resist": 0, "chaos_resist": 0, "hostile": false,
            "name": "Test Zapper", "life": 1.0, "damage": 2.0, "damage_spread": 0.5,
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

    // `groupCount="3"` on the socket group overrides gem `count="1"` for both the active skill
    // and its support-granted minion (`CalcDefence.lua:152`, `Calcs.lua:362`).
    let group_spell_only = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true" groupCount="3">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" count="1" enabled="true"/>
    </Skill>"#;
    let group_count_slots = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true" groupCount="3">
        <Gem nameSpec="CastTest" skillId="CastTest" level="1" count="1" enabled="true"/>
        <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" count="1" enabled="true"/>
    </Skill>"#;
    let spell_three = num(
        &eval_build_with_data(&data, "", group_spell_only, "")?,
        "FullDPS",
    )?;
    let group_three = num(
        &eval_build_with_data(&data, "", group_count_slots, "")?,
        "FullDPS",
    )?;
    let minion_three = group_three - spell_three;
    assert!(
        spell_three > single_spell * 2.5,
        "{spell_three} {single_spell}"
    );
    assert!(
        (minion_three - one_minion * 3.0).abs() < 1e-9,
        "{minion_three} {one_minion}"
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

const SUMMON_GROUP: &str = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true">
    <Gem nameSpec="CastTest" skillId="CastTest" level="1" enabled="true"/>
    <Gem nameSpec="SupportLivingTest" skillId="SupportLivingTest" level="1" enabled="true"/>
</Skill>"#;

#[test]
fn minion_support_exclusions_use_the_summoning_skill_types() -> Result<(), String> {
    let mut data = minion_data(0.0);
    let mut compatible = skill_with_stat_map(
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
    compatible["is_support"] = json!(true);
    compatible["require_skill_types"] = json!(["Attack", "Melee", "AND"]);
    let mut clash = compatible.clone();
    clash["id"] = json!("SupportClashPlayer");
    clash["exclude_skill_types"] = json!(["Minion", "UsedByTotem", "SummonsTotem"]);
    let skills = data["skills"].as_array_mut().ok_or("expected skills")?;
    skills.extend([compatible, clash]);

    let spell_dps = full_dps(false, 0.0)?;
    let plain_minion = full_dps(true, 0.0)? - spell_dps;
    let with_support = |support: &str| {
        let gem = format!(r#"<Gem skillId="{support}" level="1" enabled="true"/>"#);
        let slots = SUMMON_GROUP.replace("</Skill>", &format!("{gem}</Skill>"));
        num(&eval_build_with_data(&data, "", &slots, "")?, "FullDPS")
    };

    assert!((with_support("SupportClashPlayer")? - (spell_dps + plain_minion)).abs() < 1e-6);
    let expected = (spell_dps + plain_minion * 2.0) / 0.8;
    assert!((with_support("SupportMinionAttackBoost")? - expected).abs() < 1e-6);
    Ok(())
}

#[test]
fn ally_aura_uses_the_players_intelligence() -> Result<(), String> {
    let config = r#"<Input name="customMods" string="+285 to Intelligence&#10;Allies in your Presence deal 10% increased Damage per 100 Intelligence"/>"#;
    let out = eval_build_with_data(&minion_data(0.0), "", SUMMON_GROUP, config)?;
    assert_eq!(num(&out, "Int")?, 300.0);
    let spell_dps = full_dps(false, 0.0)?;
    let plain_minion = full_dps(true, 0.0)? - spell_dps;
    let buffed_minion = num(&out, "FullDPS")? - spell_dps;
    assert!(
        (buffed_minion - plain_minion * 1.3).abs() < 1e-6,
        "minion DPS with aura: {buffed_minion}, base: {plain_minion}"
    );
    Ok(())
}

#[test]
fn buff_effect_scales_global_minion_modifiers() -> Result<(), String> {
    let mut data = minion_data(0.0);
    // Sacrifice grants its minion modifiers through a global Buff list entry.
    let mut buff = skill_with_stat_map(
        "MinionBuffTest",
        Some(0.0),
        &["Buff"],
        &[],
        &json!([
            { "key": "buff_minion_dmg", "value": 100.0 },
            { "key": "buff_effect", "value": 50.0 }
        ]),
        &json!({
            "buff_minion_dmg": minion_entry("Damage", "INC"),
            "buff_effect": crate::common::map_entry("BuffEffect", "INC", None, 0)
        }),
    );
    buff["stat_sets"][0]["stat_map"]["buff_minion_dmg"]["mods"][0]["tags"] =
        json!([{ "type": "GlobalEffect", "effectType": "Buff" }]);
    data["skills"]
        .as_array_mut()
        .ok_or("expected skills")?
        .push(buff);

    let buffed_slots = format!(
        r#"{SUMMON_GROUP}<Skill enabled="true">
            <Gem nameSpec="MinionBuffTest" skillId="MinionBuffTest" level="1" enabled="true"/>
        </Skill>"#
    );
    let spell_dps = full_dps(false, 0.0)?;
    let plain_minion = full_dps(true, 0.0)? - spell_dps;
    let out = eval_build_with_data(&data, "", &buffed_slots, "")?;
    let buffed_minion = num(&out, "FullDPS")? - spell_dps;
    assert!(
        (buffed_minion - plain_minion * 2.5).abs() < 1e-6,
        "minion DPS with buff: {buffed_minion}, base: {plain_minion}"
    );
    Ok(())
}
