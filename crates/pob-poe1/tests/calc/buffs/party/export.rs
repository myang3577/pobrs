//! The buffs that a build exports for its party members with "Export Support" on (upstream
//! `buffExports` of `CalcPerform.lua`). Each box has the text of upstream `PartyTab:exportBuffs`.

use pob_core::build_xml::{PartyBox, PartyExports};
use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, eval_bundle, spell_group};
use crate::{Node, Spec, TestResult, data};

const EXPORT: &str = r#"<Import exportParty="true"/>"#;

/// A skill `id` of the types `types` whose stat gives `value` to the modifier `name` of the
/// `GlobalEffect` tag `tag`.
fn global_skill<'a>(
    id: &'a str,
    types: &'a [&'a str],
    (name, mod_type, value): (&'a str, &'a str, f64),
    tag: &Value,
) -> SkillSpec<'a> {
    SkillSpec {
        types,
        mod_type,
        tags: json!([tag]),
        ..SkillSpec::spell(id, "test_global_stat", [value, value], name)
    }
}

fn exports(
    bundle: &GameDataBundle,
    groups: &str,
    nodes: &[Node],
) -> Result<PartyExports, Box<dyn std::error::Error>> {
    let ids: Vec<u32> = nodes.iter().skip(1).map(|node| node.0).collect();
    let spec = Spec {
        nodes: &ids,
        groups,
        party: EXPORT,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, nodes, bundle)?;
    out.party_exports.ok_or_else(|| "no export".into())
}

fn aura_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "Aura"});
    let aura = global_skill(
        "TestAura",
        &["Aura", "Spell"],
        ("FireResist", "BASE", 40.0),
        &tag,
    );
    add_skill(&mut bundle, &aura)?;
    Ok(bundle)
}

const AURA_EFFECT: Node = Node(
    2,
    "Aura Effect",
    "notable",
    &["20% increased effect of Non-Curse Auras from your Skills"],
);

const AURA_LINE: &str = "40|Skill:TestAura|FireResist|BASE|-|-|type=GlobalEffect/effectType=Aura";

#[test]
fn an_aura_exports_its_modifiers_at_the_effect_on_allies() -> TestResult {
    let bundle = aura_bundle()?;
    let exports = exports(
        &bundle,
        &spell_group("TestAura", 1),
        &[START_NODE, AURA_EFFECT],
    )?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        format!("TestAura\n120\n{AURA_LINE}\n---")
    );
    Ok(())
}

#[test]
fn auras_that_affect_enemies_also_export_the_debuff() -> TestResult {
    let bundle = aura_bundle()?;
    let enemies = Node(
        3,
        "Enemies",
        "notable",
        &["Auras from your Skills which affect Allies also affect Enemies"],
    );
    let exports = exports(&bundle, &spell_group("TestAura", 1), &[START_NODE, enemies])?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        format!("TestAura\n100\n{AURA_LINE}\n---\nTestAura_Debuff\n100\n{AURA_LINE}\n---")
    );
    Ok(())
}

#[test]
fn extra_auras_have_the_source_of_upstream() -> TestResult {
    let bundle = data()?;
    let node = Node(
        4,
        "Shared",
        "notable",
        &["Nearby Allies have +10% to Fire Resistance"],
    );
    let exports = exports(&bundle, "", &[START_NODE, node])?;
    // Upstream writes the id of the passive.
    assert_eq!(
        exports.text(PartyBox::Aura),
        "extraAura\n10|Tree:4|FireResist|BASE|-|-|-\n---"
    );
    Ok(())
}

#[test]
fn a_buff_that_affects_allies_is_another_effect() -> TestResult {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "Buff", "effectName": "Shared Buff"});
    let buff = global_skill(
        "TestBuff",
        &["Buff", "Spell"],
        ("Armour", "BASE", 50.0),
        &tag,
    );
    add_skill(&mut bundle, &buff)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestBuff")
        .ok_or("missing skill")?;
    skill.base_mods = serde_json::from_value(json!([{
        "name": "SkillData", "mod_type": "LIST", "flags": 0, "keyword_flags": 0, "tags": [],
        "value": {"key": "buffAllies", "value": true},
    }]))?;
    let exports = exports(&bundle, &spell_group("TestBuff", 1), &[START_NODE])?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "otherEffects\nShared Buff|100|50|Skill:TestBuff|Armour|BASE|-|-|\
         type=GlobalEffect/effectName=Shared Buff/effectType=Buff\n---"
    );
    Ok(())
}

#[test]
fn a_warcry_writes_its_power_bonus_in_the_tag() -> TestResult {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "Warcry", "div": 5, "limit": 25});
    let cry = global_skill(
        "TestCry",
        &["Warcry"],
        ("LifeRegenPercent", "BASE", 2.0),
        &tag,
    );
    add_skill(&mut bundle, &cry)?;
    let power = Node(
        5,
        "Power",
        "notable",
        &["Warcries have a minimum of 20 Power"],
    );
    let exports = exports(&bundle, &spell_group("TestCry", 1), &[START_NODE, power])?;
    // A warcry without a cooldown is always up. 20 power gives 20 / 5 bonuses.
    assert_eq!(
        exports.text(PartyBox::Warcry),
        "TestCry\n100\n2|Skill:TestCry|LifeRegenPercent|BASE|-|-|\
         type=GlobalEffect/div=5/effectType=Warcry/limit=25/warcryPowerBonus=4\n---"
    );
    Ok(())
}

#[test]
fn curses_and_marks_export_with_the_curse_limit() -> TestResult {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "Curse"});
    let curse = global_skill(
        "TestHex",
        &["Curse", "Spell"],
        ("FireResist", "BASE", -30.0),
        &tag,
    );
    let mark = global_skill(
        "TestMark",
        &["Mark", "Curse", "Spell"],
        ("SelfCritChance", "BASE", 2.0),
        &tag,
    );
    add_skill(&mut bundle, &curse)?;
    add_skill(&mut bundle, &mark)?;
    let groups = format!(
        "{}{}",
        spell_group("TestHex", 1),
        spell_group("TestMark", 1)
    );
    let exports = exports(&bundle, &groups, &[START_NODE])?;
    assert_eq!(
        exports.text(PartyBox::Curse),
        "--- Curse Limit ---\n1\n\
         TestHex\n100\nfalse\n-30|Skill:TestHex|FireResist|BASE|-|-|type=GlobalEffect/effectType=Curse\n---\n\
         TestMark\n100\ntrue\n2|Skill:TestMark|SelfCritChance|BASE|-|-|type=GlobalEffect/effectType=Curse\n---"
    );
    Ok(())
}

#[test]
fn a_link_exports_its_modifiers_and_the_stats_that_it_reads() -> TestResult {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "Link"});
    let link = SkillSpec {
        mod_val: json!(true),
        ..global_skill(
            "TestLink",
            &["Link", "Spell"],
            ("BlockAttackChanceIsEqualToParent", "FLAG", 1.0),
            &tag,
        )
    };
    add_skill(&mut bundle, &link)?;
    let exports = exports(&bundle, &spell_group("TestLink", 1), &[START_NODE])?;
    // Upstream keeps the stat value of a flag of the stat map.
    assert_eq!(
        exports.text(PartyBox::Link),
        "TestLink\n100\n1|Skill:TestLink|BlockAttackChanceIsEqualToParent|FLAG|-|-|\
         type=GlobalEffect/effectType=Link\n---"
    );
    assert!(exports.player_mods.contains("BlockChance=0"));
    Ok(())
}

#[test]
fn the_enemy_and_the_player_export_their_conditions_and_stats() -> TestResult {
    let node = Node(
        6,
        "Exposed",
        "notable",
        &["Nearby Enemies have -10% to Fire Resistance"],
    );
    let exports = exports(&data()?, "", &[START_NODE, node])?;
    // Every enemy has the first, `Burning`, and `Poisoned` modifiers. The ailments add the
    // `Already` ones. The conditions of the calculation mode are not modifiers upstream.
    assert_eq!(
        exports.text(PartyBox::EnemyConditions),
        "Condition:AgainstDamageOverTime\nCondition:AlreadyBrittle\nCondition:AlreadyChilled\n\
         Condition:AlreadySapped\nCondition:AlreadyScorched\nCondition:AlreadyShocked\n\
         Condition:Burning\nCondition:Poisoned"
    );
    assert_eq!(
        exports.text(PartyBox::EnemyMods),
        "FireResist\n-10|Tree:6|FireResist|BASE|-|-|-"
    );
    assert_eq!(
        exports.text(PartyBox::PartyMemberStats),
        "MovementSpeedMod|percent|max=100"
    );
    Ok(())
}

#[test]
fn a_build_without_export_support_exports_nothing() -> TestResult {
    let out = eval_bundle(&Spec::default(), &[START_NODE], &data()?)?;
    assert_eq!(out.party_exports, None);
    Ok(())
}

#[test]
fn an_aura_debuff_goes_to_the_auras() -> TestResult {
    let mut bundle = data()?;
    let tag = json!({"type": "GlobalEffect", "effectType": "AuraDebuff"});
    let types = &["Aura", "Spell", "AuraAffectsEnemies"];
    let debuff = global_skill("TestDebuff", types, ("FireResist", "BASE", -15.0), &tag);
    add_skill(&mut bundle, &debuff)?;
    let exports = exports(&bundle, &spell_group("TestDebuff", 1), &[START_NODE])?;
    assert_eq!(
        exports.text(PartyBox::Aura),
        "TestDebuff\n100\n-15|Skill:TestDebuff|FireResist|BASE|-|-|\
         type=GlobalEffect/effectType=AuraDebuff\n---"
    );
    Ok(())
}

#[test]
fn numeric_config_source_keeps_the_stack_count_in_party_export() -> TestResult {
    let mut bundle = data()?;
    let mania_effect = |name: &str, scale: f64| {
        json!({
            "enemy": true,
            "replaces": false,
            "source": "{input} Mania Stacks",
            "amount": { "input": "maniaDebuffsCount", "scale": scale, "offset": 0.0, "to": 15.0 },
            "requires": null,
            "modifier": {
                "name": name,
                "mod_type": "INC",
                "value": null,
                "flags": 0,
                "keyword_flags": 0,
                "tags": [
                    { "type": "GlobalEffect", "effectType": "Debuff" },
                    { "type": "Condition", "var": "AfflictedByMania" }
                ]
            }
        })
    };
    let section: pob_data_gen::game_data::ConfigSection = serde_json::from_value(json!({
        "name": "Enemy",
        "headings": [],
        "options": [{
            "id": "mania",
            "name": "maniaDebuffsCount",
            "label": "# of Mania Stacks",
            "kind": "countAllowZero",
            "choices": [],
            "default": 15.0,
            "placeholder": null,
            "tooltip": null,
            "visibility": [],
            "implies": [],
            "hide_if_invalid": false,
            "show_all": "everywhere",
            "zero_applies": true,
            "has_apply": true,
            "effects": [
                mania_effect("DamageTaken", 4.0),
                mania_effect("ActionSpeed", -2.0)
            ]
        }]
    }))?;
    bundle.config_options.push(section);
    let spec = Spec {
        config: &[r#"<Input name="maniaDebuffsCount" number="15"/>"#],
        party: EXPORT,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle)?;
    let exports = out.party_exports.ok_or("no export")?;
    assert_eq!(
        exports.text(PartyBox::EnemyMods),
        "ActionSpeed\n\
         -30|15 Mania Stacks|ActionSpeed|INC|-|-|\
         type=GlobalEffect/effectType=Debuff,type=Condition/var=AfflictedByMania\n\
         DamageTaken\n\
         60|15 Mania Stacks|DamageTaken|INC|-|-|\
         type=GlobalEffect/effectType=Debuff,type=Condition/var=AfflictedByMania"
    );
    Ok(())
}
