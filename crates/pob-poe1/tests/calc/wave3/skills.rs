//! Regression tests for `rev-phase4-wave3` `PoE` 1 support linking, Awakened bonuses, and
//! level fallback (`F9`, `F10`, `F15`).

use serde_json::{Value, json};

use super::buffs::{SkillSpec, add_skill, enable_determination_stat_map, eval_bundle, eval_groups};
use crate::{Node, START, Spec, TestResult, data};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

#[test]
fn f9_rpn_and_requires_all_terms() -> TestResult {
    let mut bundle = data()?;
    enable_determination_stat_map(&mut bundle)?;
    let testaurasupport = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "TestAuraSupport")
        .ok_or("missing TestAuraSupport")?;
    testaurasupport.require_skill_types = vec![
        "Aura".to_owned(),
        "HasReservation".to_owned(),
        "AND".to_owned(),
    ];

    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "NoResAura",
            is_support: false,
            types: &["Aura", "Spell"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "base_physical_damage_reduction_rating",
            vals: [100.0, 120.0],
            mod_name: "Armour",
            mod_type: "BASE",
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        },
    )?;

    let out = eval_groups(
        r#"<Skill enabled="true" slot="">
            <Gem nameSpec="NoResAura" skillId="NoResAura" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="TestAuraSupport" skillId="TestAuraSupport" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        &bundle,
        true,
    )?;
    assert_eq!(out.stat("Armour"), 100.0);
    Ok(())
}

#[test]
fn f9_rpn_exclude_not_and_fixpoint_add_skill_types() -> TestResult {
    let mut bundle = data()?;
    let mut rpn = SkillSpec::support(
        "RpnExclude",
        &["Spell"],
        "support_more_damage",
        [50.0, 50.0],
        "Damage",
        "MORE",
    );
    rpn.excl = &["HasReservation", "ReservationBecomesCost", "NOT", "AND"];
    add_skill(&mut bundle, &rpn)?;

    add_skill(
        &mut bundle,
        &SkillSpec::support(
            "NeedDuration",
            &["Duration"],
            "support_more_damage",
            [20.0, 20.0],
            "Damage",
            "MORE",
        ),
    )?;

    let mut add_dur = SkillSpec::support(
        "DurationAdd",
        &["Spell"],
        "support_more_damage",
        [10.0, 10.0],
        "Damage",
        "MORE",
    );
    add_dur.add = &["Duration", "ReservationBecomesCost"];
    add_skill(&mut bundle, &add_dur)?;

    let mut bolt = SkillSpec::spell(
        "CostBolt",
        "spell_minimum_base_fire_damage",
        [100.0, 100.0],
        "FireMin",
    );
    bolt.types = &["Spell", "Damage", "HasReservation"];
    add_skill(&mut bundle, &bolt)?;

    let spec = Spec {
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="CostBolt" skillId="CostBolt" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="NeedDuration" skillId="NeedDuration" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="RpnExclude" skillId="RpnExclude" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="DurationAdd" skillId="DurationAdd" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle, false)?;
    // 100 * 1.2 (NeedDuration) * 1.5 (RpnExclude) * 1.1 (DurationAdd) = 198.
    assert!((out.stat("FireHitAverage") - 198.0).abs() < 1e-6);
    Ok(())
}

fn push_level_3(skill: &mut pob_data_gen::game_data::SkillDef, stat_val: f64) -> TestResult {
    let mut lvl = skill.levels.last().ok_or("missing level")?.clone();
    lvl.level = 3;
    skill.levels.push(lvl);
    let mut set_lvl = skill.stat_sets[0]
        .levels
        .last()
        .ok_or("missing set level")?
        .clone();
    set_lvl.level = 3;
    set_lvl.values = vec![stat_val];
    skill.stat_sets[0].levels.push(set_lvl);
    Ok(())
}

#[test]
fn f10_awakened_support_gem_property_uses_active_skill_and_aura_keywords() -> TestResult {
    let mut bundle = data()?;
    let prop_val = json!({"keyword": "grants_active_skill", "key": "level", "value": null});

    let mut awk_fire = SkillSpec::support(
        "AwkFire",
        &[],
        "supported_fire_skill_gem_level_+",
        [1.0, 1.0],
        "SupportedGemProperty",
        "LIST",
    );
    awk_fire.mod_val = prop_val.clone();
    awk_fire.tags = json!([{"type": "SkillType", "skillType": "Fire"}]);
    add_skill(&mut bundle, &awk_fire)?;

    let mut awk_ele = SkillSpec::support(
        "AwkEle",
        &[],
        "supported_elemental_skill_gem_level_+",
        [1.0, 1.0],
        "SupportedGemProperty",
        "LIST",
    );
    awk_ele.mod_val = prop_val;
    awk_ele.kw_flags = 0xE0;
    add_skill(&mut bundle, &awk_ele)?;

    add_skill(
        &mut bundle,
        &SkillSpec {
            id: "FireAura",
            is_support: false,
            types: &["Aura", "Fire", "Spell", "HasReservation"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key: "base_physical_damage_reduction_rating",
            vals: [100.0, 250.0],
            mod_name: "Armour",
            mod_type: "BASE",
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        },
    )?;
    push_level_3(bundle.skills.last_mut().ok_or("missing FireAura")?, 400.0)?;

    let mut bolt = SkillSpec::spell(
        "FireBolt",
        "spell_minimum_base_fire_damage",
        [50.0, 120.0],
        "FireMin",
    );
    bolt.types = &["Spell", "Fire", "Damage"];
    add_skill(&mut bundle, &bolt)?;
    push_level_3(bundle.skills.last_mut().ok_or("missing FireBolt")?, 200.0)?;

    let spec = Spec {
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="FireBolt" skillId="FireBolt" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="AwkFire" skillId="AwkFire" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="AwkEle" skillId="AwkEle" level="1" quality="0" enabled="true" count="1"/>
        </Skill>
        <Skill enabled="true" slot="">
            <Gem nameSpec="FireAura" skillId="FireAura" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="AwkFire" skillId="AwkFire" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="AwkEle" skillId="AwkEle" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle, false)?;
    assert_eq!(out.stat("FireHitAverage"), 200.0);
    assert_eq!(out.stat("Armour"), 400.0);
    Ok(())
}

#[test]
fn f15_support_mana_multiplier_mod_and_main_skill_max_level_fallback() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::support(
            "MultSup",
            &["Aura"],
            "support_mana_mult",
            [-20.0, -20.0],
            "SupportManaMultiplier",
            "MORE",
        ),
    )?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "CappedSpell",
            "spell_minimum_base_fire_damage",
            [50.0, 80.0],
            "FireMin",
        ),
    )?;
    bundle
        .skills
        .last_mut()
        .ok_or("missing CappedSpell")?
        .levels[1]
        .crit_chance = Some(7.0);

    let level_node = Node(
        2,
        "SpellLvl",
        "normal",
        &["+2 to Level of all Spell Skill Gems"],
    );
    let spec = Spec {
        nodes: &[2],
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="CappedSpell" skillId="CappedSpell" level="2" quality="0" enabled="true" count="1"/>
        </Skill>
        <Skill enabled="true" slot="">
            <Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="MultSup" skillId="MultSup" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE, level_node], &bundle, false)?;
    assert_eq!(out.stat("ManaReserved"), 19.0);
    assert_eq!(out.stat("CritChance"), 7.0);
    assert_eq!(out.stat("FireHitAverage"), 80.0);
    Ok(())
}
