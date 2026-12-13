//! The auras, curses, and debuffs that the skills of minions give to the player and the enemy
//! (`CalcPerform.lua:2675-2885`).

use pob_core::build_xml::PartyBox;
use serde_json::{Value, json};

use super::summoned::minion_data;
use crate::active_skills::skill_data;
use crate::common::builders::num;
use crate::common::{
    effect_lists_output, eval_build_with_raised_minions, fire_spell, gem_slot, stat_mods_skill,
};

/// A skill of a minion whose stat of `value` gives the modifier `name` of `kind` with the global
/// effect `effect_type`. `data` is the skill data, such as `enable`, which the options of the
/// Configuration tab give to the buffs and the curses of spectres and companions.
fn minion_skill(
    (id, types): (&str, &[&str]),
    (effect_type, name, kind, value): (&str, &str, &str, f64),
    data: &[(&str, f64)],
) -> Value {
    let m = json!({ "name": name, "mod_type": kind, "value": null, "flags": 0, "keyword_flags": 0,
        "tags": [{ "type": "GlobalEffect", "effectType": effect_type }] });
    let mut skill = stat_mods_skill(id, types, ("effect", value), &json!([m]));
    let data: Vec<Value> = data
        .iter()
        .map(|(key, value)| skill_data(key, &json!(value)))
        .collect();
    skill["stat_sets"][0]["base_mods"] = json!(data);
    skill
}

/// The output of the Calcs tab of a build with the spell Bolt and the minion `Weak` of
/// `SummonTest`, whose only skill is `cast`.
fn calculate(cast: Value) -> Result<pob_poe2::calc::CalcOutput, String> {
    let mut data = minion_data();
    data["minions"]["Weak"]["skill_list"] = json!([cast["id"]]);
    let skills = data["skills"].as_array_mut().ok_or("no skills")?;
    skills.extend([fire_spell("Bolt", 1.0, 1.0), cast]);
    let groups = [
        gem_slot("Bolt", false),
        r#"<Skill enabled="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#
            .to_owned(),
    ]
    .concat();
    effect_lists_output(&data, &groups, "")
}

fn hex(data: &[(&str, f64)]) -> Value {
    let curse = ("Curse", "PhysicalDamageTaken", "INC", 20.0);
    minion_skill(("Hex", &["Spell", "AppliesCurse"]), curse, data)
}

#[test]
fn a_curse_of_a_minion_needs_the_skill_data_enable() -> Result<(), String> {
    let curses = |out: &pob_poe2::calc::CalcOutput| out.strings.get("CurseList").cloned();
    assert_eq!(
        curses(&calculate(hex(&[("enable", 1.0)]))?),
        Some("Hex".to_owned())
    );
    assert_eq!(curses(&calculate(hex(&[]))?), Some(String::new()));
    Ok(())
}

#[test]
fn a_debuff_of_a_minion_counts_its_stacks() -> Result<(), String> {
    // Without the debuff, the enemy has 50% fire resistance. Two stacks of -10% make it 30%.
    let oil = ("Debuff", "FireResist", "BASE", -10.0);
    let out = calculate(minion_skill(
        ("Oil", &["Spell"]),
        oil,
        &[("stackCount", 2.0)],
    ))?;
    let debuffs = out.strings.get("CurseList").map(String::as_str);
    assert_eq!(debuffs, Some("Oil (2 stacks)"));
    let mult = num(&out, "FireEffMult")?;
    assert!((mult - 0.7).abs() < 1e-9, "{mult}");
    Ok(())
}

#[test]
fn an_aura_of_a_minion_affects_the_player() -> Result<(), String> {
    // 20% increased Life on the 65 Life of the fixture.
    let glow = ("Aura", "Life", "INC", 20.0);
    let life = |data: &[(&str, f64)]| -> Result<f64, String> {
        let out = calculate(minion_skill(
            ("Glow", &["Spell", "Aura", "Buff"]),
            glow,
            data,
        ))?;
        num(&out, "Life")
    };
    assert_eq!(life(&[])?, 65.0);
    assert_eq!(life(&[("enable", 1.0)])?, 78.0);
    Ok(())
}

#[test]
fn a_spectre_exports_its_aura_with_its_source() -> Result<(), String> {
    // The source of the aura of a spectre names the aura and the spectre (`setSpectreSource`,
    // `CalcPerform.lua:1241-1253`). The aura has 100% effect.
    let glow = ("Aura", "Life", "INC", 20.0);
    let glow = minion_skill(
        ("Glow", &["Spell", "Aura", "Buff"]),
        glow,
        &[("enable", 1.0)],
    );
    let mut data = minion_data();
    data["minions"]["Strong"]["skill_list"] = json!(["Glow"]);
    data["skills"].as_array_mut().ok_or("no skills")?.push(glow);
    let group = r#"<Skill enabled="true"><Gem nameSpec="SpectreTest" skillId="SpectreTest" level="1" enabled="true" skillMinion="Strong"/></Skill>"#;
    let raised = r#"<Spectre id="Strong"/>"#;
    let export = r#"<Import exportParty="true"/>"#;
    let out = eval_build_with_raised_minions(&data, raised, export, group, "")?;
    let exports = out.party_exports.ok_or("the build exports nothing")?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "Glow\n100\n20|Spectre:Glow - Strong|Life|INC|-|-|type=GlobalEffect/effectType=Aura\n---"
    );
    Ok(())
}
