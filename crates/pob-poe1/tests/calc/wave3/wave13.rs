//! Debuff skills on the enemy, gems that grant a second active skill, and wave 16 fixes.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use super::buffs::{SkillSpec, add_skill, eval_bundle, eval_groups};
use crate::{Gear, Node, START, Spec, TestResult, data, item};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn spell_group(id: &str, main_active_skill: u32) -> String {
    format!(
        r#"<Skill enabled="true" mainActiveSkill="{main_active_skill}" slot=""><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
    )
}

#[test]
fn debuff_raises_damage_taken_by_the_enemy() -> TestResult {
    let mut bundle = data()?;
    let spell = SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spell)?;
    let debuff = SkillSpec {
        id: "WeakenDebuff",
        is_support: false,
        types: &["Duration"],
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "weaken_damage_taken",
        vals: [25.0, 25.0],
        mod_name: "FireDamageTaken",
        mod_type: "INC",
        mod_val: Value::Null,
        kw_flags: 0,
        tags: json!([{"type": "GlobalEffect", "effectType": "Debuff"}]),
    };
    add_skill(&mut bundle, &debuff)?;
    let base = eval_groups(&spell_group("PlainSpell", 1), &bundle, true)?.stat("TotalDPS");
    let groups = format!(
        "{}{}",
        spell_group("PlainSpell", 1),
        spell_group("WeakenDebuff", 1)
    );
    let with_debuff = eval_groups(&groups, &bundle, true)?.stat("TotalDPS");
    assert!((with_debuff / base - 1.25).abs() < 1e-6, "{with_debuff}");
    Ok(())
}

#[test]
fn second_granted_effect_is_the_second_active_skill() -> TestResult {
    let mut bundle = data()?;
    for (id, damage) in [("PrimaryHit", 100.0), ("SecondaryHit", 300.0)] {
        let spec = SkillSpec::spell(id, "spell_min_fire", [damage, damage], "FireMin");
        add_skill(&mut bundle, &spec)?;
    }
    let gem = bundle
        .gems
        .iter_mut()
        .find(|gem| gem.granted_effect_id == "PrimaryHit")
        .ok_or("missing gem")?;
    gem.secondary_granted_effect_id = Some("SecondaryHit".to_owned());
    let dps = |index| -> Result<f64, Box<dyn std::error::Error>> {
        let group = spell_group("PrimaryHit", index);
        Ok(eval_groups(&group, &bundle, true)?.stat("TotalDPS"))
    };
    let ratio = dps(2)? / dps(1)?;
    assert!((ratio - 3.0).abs() < 1e-6, "ratio {ratio}");
    Ok(())
}

/// Evaluates a spell with a 1 second cooldown as the main skill.
fn cooldown_spell_output(
    name: &'static str,
) -> Result<pob_poe1::calc::Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    let spec = SkillSpec::spell(name, "spell_min_fire", [100.0, 100.0], "FireMin");
    add_skill(&mut bundle, &spec)?;
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == name)
        .ok_or("missing skill")?;
    for level in &mut skill.levels {
        level.cooldown = Some(1.0);
    }
    eval_groups(&spell_group(name, 1), &bundle, true)
}

#[test]
fn tempest_shield_trigger_rate_is_the_cap_and_replaces_speed() -> TestResult {
    let out = cooldown_spell_output("Tempest Shield")?;
    // A cooldown of 1 second rounds up to 31 server ticks of 0.033 seconds.
    let cooldown = 31.0 * 0.033;
    for (key, value) in [
        ("Cooldown", cooldown),
        ("TriggerTime", cooldown),
        ("TriggerRateCap", 1.0 / cooldown),
        ("EffectiveSourceRate", 1.0 / cooldown),
        ("SkillTriggerRate", 1.0 / cooldown),
        ("Speed", 1.0 / cooldown),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {}",
            out.stat(key)
        );
    }
    Ok(())
}

#[test]
fn automation_as_main_skill_is_never_triggered() -> TestResult {
    let out = cooldown_spell_output("Automation")?;
    // `skipEffectiveRate` sends the skill to the `SkillTriggerRate = 0` branch.
    let cooldown = 31.0 * 0.033;
    assert!((out.stat("TriggerRateCap") - 1.0 / cooldown).abs() < 1e-9);
    // The source rate is the cap even when the skill is never triggered (`CalcTriggers.lua:735`).
    assert!((out.stat("EffectiveSourceRate") - 1.0 / cooldown).abs() < 1e-9);
    assert_eq!(out.stat("SkillTriggerRate"), 0.0);
    assert_eq!(out.stat("Speed"), 0.0);
    Ok(())
}

const AURA_EFFECT: Node = Node(
    2,
    "AuraEffect",
    "notable",
    &["20% increased effect of Non-Curse Auras from your Skills"],
);
const SELF_AURAS: Node = Node(
    3,
    "SelfAuras",
    "notable",
    &["Auras from your Skills can only affect you"],
);

/// A debuff skill that gives the enemy 10% increased fire damage taken.
fn debuff_spec(tags: Value, types: &'static [&'static str]) -> SkillSpec<'static> {
    SkillSpec {
        id: "TestDebuff",
        is_support: false,
        types,
        req: &[],
        add: &[],
        excl: &[],
        stat_key: "test_damage_taken",
        vals: [10.0, 10.0],
        mod_name: "FireDamageTaken",
        mod_type: "INC",
        mod_val: Value::Null,
        kw_flags: 0,
        tags,
    }
}

/// Adds fixed `base_mods` to the skill `id`.
fn set_base_mods(bundle: &mut GameDataBundle, id: &str, mods: &Value) -> TestResult {
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == id)
        .ok_or("missing skill")?;
    skill.base_mods = serde_json::from_value(mods.clone())?;
    Ok(())
}

fn base_mod(name: &str, mod_type: &str, value: &Value, tags: &Value) -> Value {
    json!({
        "name": name, "mod_type": mod_type, "value": value, "flags": 0,
        "keyword_flags": 0, "tags": tags,
    })
}

/// Fire spell damage with the debuff divided by the damage without it.
fn debuff_ratio(
    bundle: &mut GameDataBundle,
    debuff: &SkillSpec<'_>,
    base_mods: Option<Value>,
    nodes: &[Node],
    config: &[&str],
) -> Result<f64, Box<dyn std::error::Error>> {
    add_skill(
        bundle,
        &SkillSpec::spell("PlainSpell", "spell_min_fire", [100.0, 100.0], "FireMin"),
    )?;
    add_skill(bundle, debuff)?;
    if let Some(mods) = base_mods {
        set_base_mods(bundle, debuff.id, &mods)?;
    }
    let node_ids: Vec<u32> = nodes.iter().skip(1).map(|node| node.0).collect();
    let dps = |groups: String| -> Result<f64, Box<dyn std::error::Error>> {
        let spec = Spec {
            nodes: &node_ids,
            groups: &groups,
            config,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, nodes, bundle, true)?.stat("TotalDPS"))
    };
    let base = dps(spell_group("PlainSpell", 1))?;
    let with = dps(format!(
        "{}{}",
        spell_group("PlainSpell", 1),
        spell_group(debuff.id, 1)
    ))?;
    Ok(with / base)
}

fn debuff_tag(extra: &Value) -> Value {
    let mut tag = json!({"type": "GlobalEffect", "effectType": "Debuff"});
    if let (Some(tag), Some(extra)) = (tag.as_object_mut(), extra.as_object()) {
        tag.extend(extra.clone());
    }
    json!([tag])
}

fn assert_ratio(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
}

fn stack_count_mod() -> Value {
    json!([base_mod(
        "SkillData",
        "LIST",
        &json!({"key": "stackCount", "value": 1}),
        &json!([{"type": "Multiplier", "var": "SpiderWebApplyStack",
            "limitVar": "SpiderWebApplyStackMax"}]),
    )])
}

/// `Aspect of the Spider`: the skill name makes the `aspectOfTheSpiderWebStacks` input apply.
fn spider_spec() -> SkillSpec<'static> {
    SkillSpec {
        id: "Aspect of the Spider",
        ..debuff_spec(debuff_tag(&json!({})), &["Duration"])
    }
}

/// Debuff ratio with `stacks` web stacks configured and a maximum of 5.
fn spider_ratio(stacks: u32) -> Result<f64, Box<dyn std::error::Error>> {
    let web = format!(r#"<Input name="aspectOfTheSpiderWebStacks" number="{stacks}"/>"#);
    let max = r#"<Input name="multiplierSpiderWebApplyStackMax" number="5"/>"#;
    debuff_ratio(
        &mut data()?,
        &spider_spec(),
        Some(stack_count_mod()),
        &[START_NODE],
        &[web.as_str(), max],
    )
}

#[test]
fn p1_1_skill_data_stack_count_scales_the_debuff() -> TestResult {
    assert_ratio(spider_ratio(3)?, 1.3);
    // The maximum limits the configured stacks.
    assert_ratio(spider_ratio(9)?, 1.5);
    Ok(())
}

#[test]
fn p1_1_zero_stack_count_skips_the_debuff() -> TestResult {
    let spec = debuff_spec(debuff_tag(&json!({})), &["Duration"]);
    let ratio = debuff_ratio(
        &mut data()?,
        &spec,
        Some(stack_count_mod()),
        &[START_NODE],
        &[],
    )?;
    assert_ratio(ratio, 1.0);
    Ok(())
}

#[test]
fn p1_1_debuff_without_stack_source_applies_one_stack() -> TestResult {
    let spec = debuff_spec(debuff_tag(&json!({})), &["Duration"]);
    assert_ratio(
        debuff_ratio(&mut data()?, &spec, None, &[START_NODE], &[])?,
        1.1,
    );
    Ok(())
}

#[test]
fn p2_8_effect_stack_var_is_limited_by_stack_limit() -> TestResult {
    let tag = debuff_tag(&json!({"effectStackVar": "TestStacks", "effectStackLimit": 3}));
    let spec = debuff_spec(tag, &["Duration"]);
    let stacks = json!([base_mod(
        "Multiplier:TestStacks",
        "BASE",
        &json!(5),
        &json!([])
    )]);
    assert_ratio(
        debuff_ratio(&mut data()?, &spec, Some(stacks), &[START_NODE], &[])?,
        1.3,
    );
    Ok(())
}

#[test]
fn p2_8_effect_stack_var_is_limited_by_limit_var() -> TestResult {
    let tag = debuff_tag(&json!({
        "effectStackVar": "TestStacks", "effectStackLimitVar": "TestStacksMax"
    }));
    let spec = debuff_spec(tag, &["Duration"]);
    let mods = json!([
        base_mod("Multiplier:TestStacks", "BASE", &json!(5), &json!([])),
        base_mod("Multiplier:TestStacksMax", "BASE", &json!(2), &json!([])),
    ]);
    assert_ratio(
        debuff_ratio(&mut data()?, &spec, Some(mods), &[START_NODE], &[])?,
        1.2,
    );
    Ok(())
}

fn aura_debuff() -> SkillSpec<'static> {
    let tags = json!([{"type": "GlobalEffect", "effectType": "AuraDebuff"}]);
    debuff_spec(tags, &["Aura", "Spell"])
}

#[test]
fn p2_8_aura_debuff_scales_with_aura_effect() -> TestResult {
    let ratio = debuff_ratio(
        &mut data()?,
        &aura_debuff(),
        None,
        &[START_NODE, AURA_EFFECT],
        &[],
    )?;
    assert_ratio(ratio, 1.12);
    Ok(())
}

#[test]
fn p2_8_self_auras_only_affect_you_removes_the_aura_debuff() -> TestResult {
    let ratio = debuff_ratio(
        &mut data()?,
        &aura_debuff(),
        None,
        &[START_NODE, SELF_AURAS],
        &[],
    )?;
    assert_ratio(ratio, 1.0);
    Ok(())
}

#[test]
fn p2_6_tincture_does_not_apply_as_a_flask() -> TestResult {
    let armour = |base: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let gear = [Gear {
            slot: "Flask 1",
            text: item(base, &["+500 to Armour while using a Flask"]),
        }];
        let spec = Spec {
            gear: &gear,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &data()?, true)?.stat("Armour"))
    };
    let flask = armour("Granite Flask")?;
    let tincture = armour("Ashbark Tincture")?;
    assert!(flask > tincture + 499.0, "{flask} vs {tincture}");
    Ok(())
}

#[test]
fn p2_4_vaal_skill_without_global_effect_stays_active_when_global_is_off() -> TestResult {
    let mut bundle = data()?;
    let spec = SkillSpec {
        types: &["Spell", "Damage", "Vaal"],
        ..SkillSpec::spell("SoulSpell", "spell_min_fire", [100.0, 100.0], "FireMin")
    };
    add_skill(&mut bundle, &spec)?;
    let dps = |attributes: &str| -> Result<f64, Box<dyn std::error::Error>> {
        let groups = format!(
            r#"<Skill enabled="true" mainActiveSkill="1" slot=""><Gem nameSpec="SoulSpell" skillId="SoulSpell" level="1" quality="0" enabled="true" count="1" {attributes}/></Skill>"#
        );
        let spec = Spec {
            groups: &groups,
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle, true)?.stat("TotalDPS"))
    };
    let enabled = dps(r#"enableGlobal1="true""#)?;
    assert!(enabled > 0.0);
    assert_eq!(dps(r#"enableGlobal1="false""#)?, enabled);
    Ok(())
}

#[test]
fn nearby_enemies_deal_less_damage_lowers_the_enemy_damage_mult() -> TestResult {
    let config = [r#"<Input string="Nearby Enemies deal 20% less Damage" name="customMods"/>"#];
    let spec = Spec {
        config: &config,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &data()?, true)?;
    for kind in ["Physical", "Fire", "Chaos"] {
        assert_ratio(out.stat(&format!("{kind}EnemyDamageMult")), 0.8);
    }
    Ok(())
}
