//! Shared fixtures for the `PoE` 1 calculation tests: skill bundles, stat maps, and runners.

use pob_data_gen::constants::{CharacterClass, CharacterClasses, Poe1Constants, SkillStatMapping};
use pob_data_gen::game_data::{GameDataBundle, QualityStatDef};
use pob_poe1::calc::{Poe1CalcOutput, calculate_build};
use serde_json::{Value, json};
use std::fmt::Write;

use crate::{
    Gear, Node, START, Spec, TestResult, aura_gem, base_json, build_xml, constants, data, item,
    run, stat_set, tree,
};

/// The test constants with the `Characters` row of the Marauder (class id 1) changed by `edit`.
pub(in crate::calc) fn constants_with_marauder(
    edit: impl FnOnce(&mut CharacterClass),
) -> Result<Poe1Constants, Box<dyn std::error::Error>> {
    let mut constants = constants()?;
    let mut marauder = constants
        .characters
        .get(1)
        .cloned()
        .ok_or("no Marauder row")?;
    edit(&mut marauder);
    constants.characters = CharacterClasses::try_from(vec![marauder])?;
    Ok(constants)
}

/// A `Rusted Sword` in the main hand that deals 15 physical damage.
pub(in crate::calc) fn rusted_sword() -> [Gear; 1] {
    [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &["Quality: 0", "Physical Damage: 15"]),
    }]
}

pub(in crate::calc) fn mapping_entry(
    name: &str,
    mod_type: &str,
    value: &Value,
    kw_flags: u32,
    tags: &Value,
) -> serde_json::Result<SkillStatMapping> {
    serde_json::from_value(json!({
        "mods": [{
            "name": name,
            "mod_type": mod_type,
            "value": value,
            "flags": 0,
            "keyword_flags": kw_flags,
            "tags": tags
        }],
        "groups": [],
        "div": null,
        "mult": null,
        "value": null,
        "base": null,
        "skill_flag": null
    }))
}

pub(in crate::calc) struct SkillSpec<'a> {
    pub(in crate::calc) id: &'a str,
    pub(in crate::calc) is_support: bool,
    pub(in crate::calc) types: &'a [&'a str],
    pub(in crate::calc) req: &'a [&'a str],
    pub(in crate::calc) add: &'a [&'a str],
    pub(in crate::calc) excl: &'a [&'a str],
    pub(in crate::calc) stat_key: &'a str,
    pub(in crate::calc) vals: [f64; 2],
    pub(in crate::calc) mod_name: &'a str,
    pub(in crate::calc) mod_type: &'a str,
    pub(in crate::calc) mod_val: Value,
    pub(in crate::calc) kw_flags: u32,
    pub(in crate::calc) tags: Value,
}

impl<'a> SkillSpec<'a> {
    pub(in crate::calc) fn support(
        id: &'a str,
        req: &'a [&'a str],
        stat_key: &'a str,
        vals: [f64; 2],
        mod_name: &'a str,
        mod_type: &'a str,
    ) -> Self {
        Self {
            id,
            is_support: true,
            types: &[],
            req,
            add: &[],
            excl: &[],
            stat_key,
            vals,
            mod_name,
            mod_type,
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([]),
        }
    }

    pub(in crate::calc) fn spell(
        id: &'a str,
        stat_key: &'a str,
        vals: [f64; 2],
        mod_name: &'a str,
    ) -> Self {
        Self {
            id,
            is_support: false,
            types: &["Spell", "Damage"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key,
            vals,
            mod_name,
            mod_type: "BASE",
            mod_val: Value::Null,
            kw_flags: 0,
            tags: json!([]),
        }
    }
}

pub(in crate::calc) fn add_skill(bundle: &mut GameDataBundle, spec: &SkillSpec<'_>) -> TestResult {
    let mapping = mapping_entry(
        spec.mod_name,
        spec.mod_type,
        &spec.mod_val,
        spec.kw_flags,
        &spec.tags,
    )?;
    let mut stat_sets = stat_set(spec.stat_key, spec.vals);
    stat_sets[0]["base_flags"] = json!(crate::skill_flags(spec.types));
    stat_sets[0]["stat_map"] = json!({ spec.stat_key: mapping });
    let levels = crate::skill_levels(&json!({"crit_chance": 6.0}));
    let skill_json = pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": spec.id,
        "name": spec.id,
        "is_support": spec.is_support,
        "cast_time": if spec.is_support { Value::Null } else { json!(1.0) },
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": spec.types,
        "require_skill_types": spec.req,
        "add_skill_types": spec.add,
        "add_flags": crate::skill_flags(spec.add),
        "exclude_skill_types": spec.excl,
        "levels": levels,
        "stat_sets": stat_sets,
    }));
    let mut gem = aura_gem(spec.id, spec.is_support);
    gem["name"] = json!(spec.id);
    bundle.gems.push(serde_json::from_value(gem)?);
    bundle.skills.push(serde_json::from_value(skill_json)?);
    Ok(())
}

pub(in crate::calc) fn eval_groups(
    groups: &str,
    bundle: &GameDataBundle,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        groups,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle)
}

pub(in crate::calc) fn eval_bundle(
    spec: &Spec<'_>,
    nodes: &[Node],
    bundle: &GameDataBundle,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let indexed: GameDataBundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    Ok(calculate_build(
        &build_xml(spec)?,
        &tree(nodes)?,
        &indexed,
        &constants()?,
        crate::parser(),
    )?)
}

/// Adds a quality stat to Determination.
pub(in crate::calc) fn add_determination_quality(
    bundle: &mut GameDataBundle,
    stat: &str,
    per_quality: f64,
) -> TestResult {
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    det.quality_stats.push(QualityStatDef {
        stat: stat.to_owned(),
        per_quality,
        stat_set_indexes: Vec::new(),
    });
    Ok(())
}

pub(in crate::calc) fn add_flag_aura(
    bundle: &mut GameDataBundle,
    consts: &mut Poe1Constants,
    id: &str,
    stat_key: &str,
    mod_name: &str,
    mod_type: &str,
    mod_val: Value,
) -> TestResult {
    let aura_tags = json!([{"type": "GlobalEffect", "effectType": "Aura"}]);
    consts.skill_stat_map.insert(
        stat_key.to_owned(),
        mapping_entry(mod_name, mod_type, &mod_val, 0, &aura_tags)?,
    );
    add_skill(
        bundle,
        &SkillSpec {
            id,
            is_support: false,
            types: &["Aura", "Spell"],
            req: &[],
            add: &[],
            excl: &[],
            stat_key,
            vals: [1.0, 1.0],
            mod_name,
            mod_type,
            mod_val,
            kw_flags: 0,
            tags: aura_tags,
        },
    )?;
    Ok(())
}

pub(in crate::calc) fn eval_main(
    bundle: &GameDataBundle,
    consts: &Poe1Constants,
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    Ok(calculate_build(
        &build_xml(spec)?,
        &tree(nodes)?,
        &bundle,
        consts,
        crate::parser(),
    )?)
}

/// A support for spells that adds one stat with the value 100.
pub(in crate::calc) fn make_spell_support(id: &str, stat_key: &str) -> Value {
    pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id, "name": id, "is_support": true, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": ["Spell"], "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [
            {"stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": null, "damage_effectiveness": null,
             "base_multiplier": null, "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}}
        ],
        "stat_sets": [{
            "base_flags": [], "stat_map": {},
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": [stat_key], "constant_stats": [],
            "levels": [{"level": 1, "actor_level": null, "stat_interpolation": [1],
                        "values": [100.0]}]
        }]
    }))
}

pub(in crate::calc) fn make_spell_skill(id: &str, elem_type: &str) -> Value {
    pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
        "id": id,
        "name": id,
        "is_support": false,
        "cast_time": 1.0,
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": ["Spell", "Damage", elem_type],
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [
            {"stat_interpolation": [], "level": 1, "level_requirement": 1, "crit_chance": 0.0,
             "damage_effectiveness": 1.0, "base_multiplier": null,
             "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}},
            {"stat_interpolation": [], "level": 2, "level_requirement": 4, "crit_chance": 0.0,
             "damage_effectiveness": 1.0, "base_multiplier": null,
             "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}}
        ],
        "stat_sets": [{
            "stat_map": {},
            "label": null,
            "base_flags": ["spell"],
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "stat_keys": ["spell_minimum_base_fire_damage", "spell_maximum_base_fire_damage"],
            "constant_stats": [],
            "levels": [
                {"level": 1, "actor_level": null, "stat_interpolation": [1, 1],
                 "values": [10.0, 10.0]},
                {"level": 2, "actor_level": null, "stat_interpolation": [1, 1],
                 "values": [25.0, 25.0]}
            ]
        }]
    }))
}

pub(in crate::calc) fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

/// Asserts the trigger keys of a skill that triggers every `action` seconds without a source
/// skill (`globalTrigger`).
pub(in crate::calc) fn assert_global_trigger(out: &Poe1CalcOutput, action: f64) {
    for (key, value) in [
        ("TriggerRateCap", 1.0 / action),
        ("EffectiveSourceRate", 1.0 / action),
        ("SkillTriggerRate", 1.0 / action),
        ("Speed", 1.0 / action),
        ("TriggerTime", action),
        ("Time", action),
    ] {
        assert!(
            (out.stat(key) - value).abs() < 1e-9,
            "{key}: {} != {value}",
            out.stat(key)
        );
    }
}

/// Recharge is rounded to whole points, so ratios are only close.
pub(in crate::calc) fn assert_ratio(value: f64, base: f64, expected: f64) {
    assert!(
        (value / base - expected).abs() < 0.01,
        "expected {expected}, got {}",
        value / base
    );
}

pub(in crate::calc) const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

pub(in crate::calc) fn gem(name: &str) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\"/>"
    )
}

pub(in crate::calc) fn group(gems: &[&str]) -> String {
    let gems: String = gems.iter().map(|name| gem(name)).collect();
    format!("<Skill enabled=\"true\" slot=\"\">{gems}</Skill>")
}

pub(in crate::calc) fn eval(
    bundle: &GameDataBundle,
    groups: &str,
    nodes: &[Node],
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let node_ids: Vec<u32> = nodes.iter().skip(1).map(|node| node.0).collect();
    let spec = Spec {
        nodes: &node_ids,
        groups,
        config,
        ..Spec::default()
    };
    eval_bundle(&spec, nodes, bundle)
}

pub(in crate::calc) fn with_skills(
    skills: &[SkillSpec<'_>],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for spec in skills {
        add_skill(&mut bundle, spec)?;
    }
    Ok(bundle)
}

/// Gives the skill `id` the `SkillData` `key` through its `base_mods` (upstream `baseMods`).
pub(in crate::calc) fn set_skill_data(
    bundle: &mut GameDataBundle,
    id: &str,
    key: &str,
    value: &Value,
) -> TestResult {
    let skill = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == id)
        .ok_or("missing skill")?;
    skill.base_mods.push(serde_json::from_value(json!({
        "name": "SkillData",
        "mod_type": "LIST",
        "value": {"key": key, "value": value},
        "flags": 0,
        "keyword_flags": 0,
        "tags": [],
    }))?);
    Ok(())
}

pub(in crate::calc) fn aura_spec<'a>(
    id: &'a str,
    stat: &'a str,
    value: f64,
    mod_name: &'a str,
) -> SkillSpec<'a> {
    SkillSpec {
        types: &["Aura", "Spell"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        ..SkillSpec::spell(id, stat, [value, value], mod_name)
    }
}

pub(in crate::calc) fn check_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

/// Rounds up to server ticks like the upstream `m_ceil(x * tickRate) / tickRate`.
pub(in crate::calc) fn ticks(seconds: f64) -> f64 {
    (seconds / TICK - 1e-9).ceil() * TICK
}

pub(in crate::calc) const TICK: f64 = 0.033;

pub(in crate::calc) fn run_with_extra_bases(
    spec: &Spec<'_>,
    nodes: &[Node],
    bases: &[(&str, &str)],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    // The base lookup index is built when the bundle is deserialized.
    let mut value = serde_json::to_value(data()?)?;
    let list = value["bases"].as_array_mut().ok_or("missing bases")?;
    // A weapon needs weapon stats to fit the main hand (`ItemsTabClass:IsItemValidForSlot`).
    let sword = list.iter().find(|base| base["name"] == "Rusted Sword");
    let weapon = sword.map_or(Value::Null, |sword| sword["weapon"].clone());
    for (name, item_type) in bases {
        let is_weapon = *item_type == "Bow";
        let stats = if is_weapon { &weapon } else { &Value::Null };
        list.push(base_json(name, item_type, &Value::Null, stats));
    }
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    Ok(calculate_build(
        &build_xml(spec)?,
        &tree(nodes)?,
        &bundle,
        &constants()?,
        crate::parser(),
    )?)
}

pub(in crate::calc) fn spell_group(id: &str, main_active_skill: u32) -> String {
    format!(
        r#"<Skill enabled="true" mainActiveSkill="{main_active_skill}" slot=""><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1"/></Skill>"#
    )
}

/// Calculates `spec` with player modifiers that test auras grant. Each entry is a mod name, mod
/// type, and value.
pub(in crate::calc) fn run_with_mods(
    mut bundle: GameDataBundle,
    mods: &[(&str, &str, Value)],
    spec: &Spec<'_>,
    nodes: &[Node],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let mut consts = constants()?;
    let mut groups = spec.groups.to_owned();
    for (i, (name, mod_type, value)) in mods.iter().enumerate() {
        let id = format!("TestAura{i}");
        add_flag_aura(
            &mut bundle,
            &mut consts,
            &id,
            &format!("test_stat_{i}"),
            name,
            mod_type,
            value.clone(),
        )?;
        write!(
            groups,
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"{id}\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
             enableGlobal1=\"true\"/></Skill>"
        )?;
    }
    eval_main(
        &bundle,
        &consts,
        &Spec {
            groups: &groups,
            ..*spec
        },
        nodes,
    )
}

pub(in crate::calc) fn with_mods(
    mods: &[(&str, &str, Value)],
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        config,
        ..Spec::default()
    };
    run_with_mods(data()?, mods, &spec, &[START_NODE])
}

pub(in crate::calc) const ENERGY_SHIELD: Node =
    Node(2, "ES", "notable", &["+1000 to maximum Energy Shield"]);

pub(in crate::calc) use super::skill_fixtures::{
    bundle_with_types, make_gem_def, test_attack_skill,
};

/// Stats of a character with the passive `lines` and the options `config`.
pub(in crate::calc) fn stats(
    lines: &'static [&'static str],
    config: &[&str],
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        nodes: &[2],
        config,
        ..Spec::default()
    };
    run(&spec, &[START_NODE, Node(2, "Lines", "normal", lines)])
}
