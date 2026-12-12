//! The buffs that a build exports for party members with "Export Support" on (upstream
//! `buffExports` of `CalcPerform.lua` and `PartyTab:exportBuffs`). Each test checks the text of
//! a box, in the format of upstream exports.

use pob_core::build_xml::{PartyBox, PartyExports};
use serde_json::{Value, json};

use crate::common::{eval_build_with_data, stat_mods_skill};

const EXPORT: &str = r#"<Import exportParty="true"/>"#;

/// A gem group of the skill `id` whose global effects apply.
fn group(id: &str) -> String {
    format!(
        r#"<Skill enabled="true"><Gem nameSpec="{id}" skillId="{id}" level="1" enabled="true" enableGlobal1="true"/></Skill>"#
    )
}

/// A skill whose stat `<id>_stat` of `value` gives the global modifier `name` of `kind` to its
/// effect of the type `effect_type`, with the extra fields `fields` in its tag, and the modifiers
/// `own` to the skill.
fn effect_skill(
    id: &str,
    types: &[&str],
    (name, kind, value): (&str, &str, f64),
    (effect_type, fields): (&str, Value),
) -> Value {
    with_own_mods(id, types, (name, kind, value), (effect_type, fields), &[])
}

fn with_own_mods(
    id: &str,
    types: &[&str],
    (name, kind, value): (&str, &str, f64),
    (effect_type, fields): (&str, Value),
    own: &[&str],
) -> Value {
    let mut tag = json!({ "type": "GlobalEffect", "effectType": effect_type });
    if let (Some(tag), Some(fields)) = (tag.as_object_mut(), fields.as_object()) {
        tag.extend(fields.clone());
    }
    let stat = format!("{id}_stat");
    let flag = |name: &&str| {
        json!({ "name": name, "mod_type": "FLAG", "value": null, "flags": 0,
            "keyword_flags": 0, "tags": [] })
    };
    let mut mods = vec![
        json!({ "name": name, "mod_type": kind, "value": null, "flags": 0,
        "keyword_flags": 0, "tags": [tag] }),
    ];
    mods.extend(own.iter().map(flag));
    stat_mods_skill(id, types, (&stat, value), &json!(mods))
}

/// The exports of a build with the skills `skills`, each in its own group, and the config
/// inputs `config`.
fn exports(skills: &[Value], config: &str) -> Result<PartyExports, String> {
    let groups: String = skills
        .iter()
        .filter_map(|skill| skill["id"].as_str())
        .map(group)
        .collect();
    let data = json!({ "skills": skills });
    let out = eval_build_with_data(&data, EXPORT, &groups, config)?;
    out.party_exports
        .ok_or_else(|| "the build exports nothing".to_owned())
}

const NO_BOSS: &str = r#"<Input name="enemyIsBoss" string="None"/>"#;

#[test]
fn a_build_without_export_support_exports_nothing() -> Result<(), String> {
    let aura = effect_skill(
        "TestAura",
        &["Aura"],
        ("FireResist", "BASE", 10.0),
        ("Aura", json!({})),
    );
    let data = json!({ "skills": [aura] });
    let out = eval_build_with_data(&data, "", &group("TestAura"), "")?;
    assert_eq!(out.party_exports, None);
    Ok(())
}

#[test]
fn an_aura_debuff_of_the_name_of_an_aura_is_its_debuff() -> Result<(), String> {
    let fields = json!({ "effectName": "Shared" });
    let aura = effect_skill(
        "TestAura",
        &["Aura"],
        ("FireResist", "BASE", 10.0),
        ("Aura", fields.clone()),
    );
    let debuff = effect_skill(
        "TestAuraDebuff",
        &["Aura"],
        ("ColdResist", "BASE", -5.0),
        ("AuraDebuff", fields),
    );
    let exports = exports(&[aura, debuff], NO_BOSS)?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "Shared\n100\n\
         10|Skill:TestAura|FireResist|BASE|-|-|type=GlobalEffect/effectName=Shared/effectType=Aura\n---\n\
         Shared_Debuff\n100\n\
         -5|Skill:TestAuraDebuff|ColdResist|BASE|-|-|type=GlobalEffect/effectName=Shared/effectType=AuraDebuff\n---"
    );
    // The enemy modifiers leave out those of aura debuffs, which the Aura box has.
    assert_eq!(exports.text(PartyBox::EnemyMods), "");
    Ok(())
}

#[test]
fn a_buff_that_applies_to_allies_is_an_other_effect() -> Result<(), String> {
    let buff = with_own_mods(
        "TestBuff",
        &["Buff"],
        ("Life", "BASE", 5.0),
        ("Buff", json!({})),
        &["BuffAppliesToAllies"],
    );
    let exports = exports(&[buff], NO_BOSS)?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "otherEffects\nTestBuff|100|5|Skill:TestBuff|Life|BASE|-|-|type=GlobalEffect/effectType=Buff\n---"
    );
    Ok(())
}

#[test]
fn a_warcry_writes_its_power_bonus_into_its_tag() -> Result<(), String> {
    let cry = effect_skill(
        "TestCry",
        &["Warcry"],
        ("Speed", "INC", 2.0),
        ("Warcry", json!({ "div": 5, "limit": 30 })),
    );
    // A boss gives 20 warcry power: the bonus is floor(min(20, 30) / 5). "Max Hit" makes the
    // uptime 1.
    let config = r#"<Input name="warcryMode" string="MAX"/>"#;
    assert_eq!(
        exports(&[cry], config)?.text(PartyBox::Warcry),
        "TestCry\n100\n\
         2|Skill:TestCry|Speed|INC|-|-|type=GlobalEffect/div=5/effectType=Warcry/limit=30/warcryPowerBonus=4\n---"
    );
    Ok(())
}

#[test]
fn curses_and_marks_follow_the_curse_limit() -> Result<(), String> {
    let curse = effect_skill(
        "TestCurse",
        &["Curse"],
        ("FireResist", "BASE", -10.0),
        ("Curse", json!({})),
    );
    let mark = effect_skill(
        "TestMark",
        &["Mark"],
        ("DamageTaken", "INC", 10.0),
        ("Curse", json!({})),
    );
    // The limit adds the curse limit and the mark limit of the player, 1 each.
    assert_eq!(
        exports(&[curse, mark], NO_BOSS)?.text(PartyBox::Curse),
        "--- Curse Limit ---\n2\n\
         TestCurse\n100\nfalse\n\
         -10|Skill:TestCurse|FireResist|BASE|-|-|type=GlobalEffect/effectType=Curse\n---\n\
         TestMark\n100\ntrue\n\
         10|Skill:TestMark|DamageTaken|INC|-|-|type=GlobalEffect/effectType=Curse\n---"
    );
    Ok(())
}

#[test]
fn a_link_exports_the_stat_of_the_player_that_it_reads() -> Result<(), String> {
    let link = effect_skill(
        "TestLink",
        &["Link"],
        ("BlockAttackChanceIsEqualToParent", "FLAG", 1.0),
        ("Link", json!({})),
    );
    let exports = exports(&[link], NO_BOSS)?;
    // A flag of a stat keeps the value of the stat (`mergeLevelMod`).
    assert_eq!(
        exports.text(PartyBox::Link),
        "TestLink\n100\n\
         1|Skill:TestLink|BlockAttackChanceIsEqualToParent|FLAG|-|-|type=GlobalEffect/effectType=Link\n---"
    );
    assert_eq!(
        exports.text(PartyBox::PartyMemberStats),
        "BlockChance=0\nMovementSpeedMod|percent|max=100"
    );
    Ok(())
}

#[test]
fn extra_auras_and_enemy_debuffs_export() -> Result<(), String> {
    let debuff = effect_skill(
        "TestDebuff",
        &["Spell"],
        ("FireResist", "BASE", -10.0),
        ("Debuff", json!({})),
    );
    let extra = r#"<Input name="customMods" string="Allies in your Presence have +10% to Fire Resistance"/>"#;
    let exports = exports(&[debuff], &format!("{NO_BOSS}{extra}"))?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "extraAura\n10|Config:Custom|FireResist|BASE|-|-|-\n---"
    );
    assert_eq!(
        exports.text(PartyBox::EnemyMods),
        "FireResist\n-10|Skill:TestDebuff|FireResist|BASE|-|-|type=GlobalEffect/effectType=Debuff"
    );
    // Upstream makes these conditions modifiers of the enemy in every build, and the config
    // gives the others.
    assert_eq!(
        exports.text(PartyBox::EnemyConditions),
        "Condition:AgainstDamageOverTime\nCondition:AlreadyChilled\nCondition:AlreadyShocked\n\
         Condition:Burning\nCondition:Poisoned"
    );
    Ok(())
}
