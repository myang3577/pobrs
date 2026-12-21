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
/// Configuration tab give to the buffs and the curses of specters and companions.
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
    // 20% increased Life on the 42 Life of the fixture.
    let glow = ("Aura", "Life", "INC", 20.0);
    let life = |data: &[(&str, f64)]| -> Result<f64, String> {
        let out = calculate(minion_skill(
            ("Glow", &["Spell", "Aura", "Buff"]),
            glow,
            data,
        ))?;
        num(&out, "Life")
    };
    assert_eq!(life(&[])?, 42.0);
    assert_eq!(life(&[("enable", 1.0)])?, 50.0);
    Ok(())
}

#[test]
fn a_specter_exports_its_aura_with_its_source() -> Result<(), String> {
    // The source of the aura of a specter names the aura and the specter (`setSpectreSource`,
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

/// Evaluates a build with `SummonTest` (summoning `Weak` with `Bite` and `cast`) as group 1 and
/// `Bolt` as group 2, using custom modifiers `custom`.
fn eval_main_minion(cast: Value, custom: &str) -> Result<pob_poe2::calc::CalcOutput, String> {
    let mut data = minion_data();
    data["minions"]["Weak"]["skill_list"] = json!(["Bite", cast["id"]]);
    data["skills"].as_array_mut().ok_or("no skills")?.push(cast);
    let groups = r#"<Skill enabled="true" mainActiveSkill="1">
        <Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
    let config = format!(r#"<Input name="customMods" string="{custom}"/>"#);
    effect_lists_output(&data, groups, &config)
}

#[test]
fn a_buff_of_the_main_minion_applies_to_itself_and_scales_with_its_buff_effect()
-> Result<(), String> {
    // Base minion life is 200 (100 base * 2.0 mult). A 20% INC Life buff makes it 240; with 50%
    // increased Buff Effect on the minion, floor(20 * 1.5) = 30% -> 260 (`CalcPerform.lua:2704`).
    let enrage = minion_skill(
        ("Enrage", &["Buff"]),
        ("Buff", "Life", "INC", 20.0),
        &[("enable", 1.0)],
    );
    let base = eval_main_minion(enrage.clone(), "")?;
    assert_eq!(num(&base, "Minion.Life")?, 240.0);
    assert_eq!(
        base.strings.get("Minion.BuffList").map(String::as_str),
        Some("Enrage")
    );
    let scaled = eval_main_minion(enrage, "Minions have 50% increased Buff Effect")?;
    assert_eq!(num(&scaled, "Minion.Life")?, 260.0);
    Ok(())
}

#[test]
fn an_aura_of_a_minion_affects_the_main_minion_and_scales_with_its_aura_effect()
-> Result<(), String> {
    // Base minion life is 200. A 20% INC Life aura makes it 240; with 50% increased effect of
    // Auras on Minions (`AuraEffectOnSelf`), floor(20 * 1.5) = 30% -> 260 (`CalcPerform.lua:2759`).
    let glow = minion_skill(
        ("Glow", &["Spell", "Aura", "Buff"]),
        ("Aura", "Life", "INC", 20.0),
        &[("enable", 1.0)],
    );
    let base = eval_main_minion(glow.clone(), "")?;
    assert_eq!(num(&base, "Minion.Life")?, 240.0);
    let scaled = eval_main_minion(glow, "50% increased effect of Auras on your Minions")?;
    assert_eq!(num(&scaled, "Minion.Life")?, 260.0);
    Ok(())
}

#[test]
fn main_minion_modifiers_scale_its_curses_only_when_it_is_the_main_skill() -> Result<(), String> {
    // Upstream initializes only `env.minion.modDB` before the buff loop (`CalcPerform.lua:1296`).
    // A 15% PhysicalDamageTaken curse scales to floor(15 * 1.5) = 22% when the minion is main,
    // and stays 15% when another skill is main (matching Docker A/B on Serpent Shaman).
    let curse = minion_skill(
        ("Vuln", &["Spell", "AppliesCurse"]),
        ("Curse", "DamageTaken", "INC", 15.0),
        &[("enable", 1.0)],
    );
    let no_boss =
        r#"<Input name="enemyIsBoss" string="None"/><Input name="enemyFireResist" number="0"/>"#;
    let custom = "Minions have 50% increased Curse Effect";
    let eval_with = |extra_cfg: &str| -> Result<pob_poe2::calc::CalcOutput, String> {
        let mut data = minion_data();
        data["minions"]["Weak"]["skill_list"] = json!(["Bite", "Vuln"]);
        data["skills"]
            .as_array_mut()
            .ok_or("no skills")?
            .push(curse.clone());
        let groups = r#"<Skill enabled="true" mainActiveSkill="1">
            <Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;
        effect_lists_output(&data, groups, &format!("{no_boss}{extra_cfg}"))
    };
    let base_main = eval_with("")?;
    let as_main = eval_with(&format!(r#"<Input name="customMods" string="{custom}"/>"#))?;
    let ratio = num(&as_main, "Minion.TotalDPS")? / num(&base_main, "Minion.TotalDPS")?;
    assert!((ratio - 1.22 / 1.15).abs() < 1e-6, "{ratio}");

    let mut data = minion_data();
    data["minions"]["Weak"]["skill_list"] = json!(["Bite", "Vuln"]);
    let skills = data["skills"].as_array_mut().ok_or("no skills")?;
    skills.extend([fire_spell("Bolt", 1.0, 1.0), curse]);
    let groups = [
        gem_slot("Bolt", false),
        r#"<Skill enabled="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#
            .to_owned(),
    ]
    .concat();
    let other_main = effect_lists_output(
        &data,
        &groups,
        &format!(r#"{no_boss}<Input name="customMods" string="{custom}"/>"#),
    )?;
    let other_mult = num(&other_main, "FireEffMult")?;
    assert!((other_mult - 1.15).abs() < 1e-6, "{other_mult}");
    Ok(())
}
