//! Regression tests for `rev-phase4-wave3` `PoE` 1 buff and aura fixes (`F8`, `F12`-`F14`).

use pob_data_gen::constants::SkillStatMapping;
use pob_data_gen::game_data::{GameDataBundle, QualityStatDef};
use pob_poe1::calc::{Poe1CalcOutput, calculate_build_with_constants};
use serde_json::{Value, json};

use crate::{Node, START, Spec, TestResult, build_xml, constants, data, run, tree};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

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
    let mut stat_sets = crate::stat_set(spec.stat_key, spec.vals);
    stat_sets[0]["stat_map"] = json!({ spec.stat_key: mapping });
    let levels = crate::skill_levels(&json!({"crit_chance": 6.0}));
    let skill_json = json!({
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
        "exclude_skill_types": spec.excl,
        "levels": levels,
        "stat_sets": stat_sets,
    });
    let mut gem = crate::aura_gem(spec.id, spec.is_support);
    gem["name"] = json!(spec.id);
    bundle.gems.push(serde_json::from_value(gem)?);
    bundle.skills.push(serde_json::from_value(skill_json)?);
    Ok(())
}

pub(in crate::calc) fn eval_groups(
    groups: &str,
    bundle: &GameDataBundle,
    with_consts: bool,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let spec = Spec {
        groups,
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle, with_consts)
}

pub(in crate::calc) fn eval_bundle(
    spec: &Spec<'_>,
    nodes: &[Node],
    bundle: &GameDataBundle,
    with_consts: bool,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let indexed: GameDataBundle = serde_json::from_value(serde_json::to_value(bundle)?)?;
    let consts = if with_consts {
        Some(constants()?)
    } else {
        None
    };
    Ok(calculate_build_with_constants(
        &build_xml(spec)?,
        &tree(nodes)?,
        &indexed,
        consts.as_ref(),
    )?)
}

pub(in crate::calc) fn enable_determination_stat_map(bundle: &mut GameDataBundle) -> TestResult {
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    det.stat_sets[0].stat_map.insert(
        "base_physical_damage_reduction_rating".to_owned(),
        mapping_entry(
            "Armour",
            "BASE",
            &Value::Null,
            0,
            &json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        )?,
    );
    Ok(())
}

#[test]
fn f8_reservation_efficiency_zero_or_negative_100_does_not_div_by_zero() -> TestResult {
    for stats in [
        &["100% reduced Reservation Efficiency of Skills"][..],
        &["100% less Reservation Efficiency of Skills"][..],
    ] {
        let node = Node(2, "ZeroEff", "normal", stats);
        let spec = Spec {
            nodes: &[2],
            groups: r#"<Skill enabled="true" slot=""><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>"#,
            ..Spec::default()
        };
        let out = run(&spec, &[START_NODE, node])?;
        assert!(out.stat("ManaUnreserved").is_finite());
        assert_eq!(out.stat("ManaReserved"), 0.0);
        assert_eq!(out.stat("ManaUnreserved"), 47.0);
    }
    Ok(())
}

#[test]
fn f12_active_non_global_stat_map_and_support_global_effect() -> TestResult {
    let mut bundle = data()?;
    enable_determination_stat_map(&mut bundle)?;
    let det = bundle
        .skills
        .iter_mut()
        .find(|s| s.id == "Determination")
        .ok_or("missing Determination")?;
    det.quality_stats.push(QualityStatDef {
        stat: "aura_effect_+%".to_owned(),
        per_quality: 2.5,
        stat_set_indexes: Vec::new(),
    });
    let mut surge = SkillSpec::support(
        "SurgeSup",
        &["Spell"],
        "support_arcane_surge_cast_speed_+%",
        [20.0, 20.0],
        "ArcaneSurgeCastSpeed",
        "MAX",
    );
    surge.tags = json!([{
        "type": "GlobalEffect",
        "effectType": "Buff",
        "effectName": "Arcane Surge",
        "unscalable": true
    }]);
    add_skill(&mut bundle, &surge)?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "PlainSpell",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;

    let out = eval_groups(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="PlainSpell" skillId="PlainSpell" level="1" quality="0" enabled="true" count="1"/>
            <Gem nameSpec="SurgeSup" skillId="SurgeSup" level="1" quality="0" enabled="true" count="1"/>
        </Skill>
        <Skill enabled="true" slot="">
            <Gem nameSpec="Determination" skillId="Determination" level="1" quality="20" enabled="true" count="1"/>
        </Skill>"#,
        &bundle,
        true,
    )?;
    assert_eq!(out.stat("Armour"), 150.0);
    assert!((out.stat("Speed") - 1.2).abs() < 1e-6);
    Ok(())
}

#[test]
fn f13_inactive_weapon_swap_socket_groups_are_excluded() -> TestResult {
    let groups = r#"
        <Skill enabled="true" slot="Weapon 1"><Gem nameSpec="Determination" skillId="Determination" level="1" quality="0" enabled="true" count="1"/></Skill>
        <Skill enabled="true" slot="Weapon 1 Swap"><Gem nameSpec="Determination" skillId="Determination" level="2" quality="0" enabled="true" count="1"/></Skill>
    "#;
    let main_out = run(
        &Spec {
            groups,
            ..Spec::default()
        },
        &[START_NODE],
    )?;
    assert_eq!(main_out.stat("Armour"), 100.0);

    let mut swap_doc = build_xml(&Spec {
        groups,
        ..Spec::default()
    })?;
    swap_doc.item_sets[0].use_second_weapon_set = true;
    let swap_out =
        calculate_build_with_constants(&swap_doc, &tree(&[START_NODE])?, &data()?, None)?;
    assert_eq!(swap_out.stat("Armour"), 120.0);
    Ok(())
}

#[test]
fn f14_named_buffs_onslaught_flag_and_arcane_surge_damage() -> TestResult {
    let mut bundle = data()?;
    add_skill(
        &mut bundle,
        &SkillSpec::spell(
            "BuffCarrier",
            "spell_minimum_base_fire_damage",
            [100.0, 100.0],
            "FireMin",
        ),
    )?;
    let carrier = bundle.skills.last_mut().ok_or("missing BuffCarrier")?;
    let ss = &mut carrier.stat_sets[0];
    ss.stat_keys.extend([
        "grant_onslaught".to_owned(),
        "grant_arcane_surge_damage".to_owned(),
    ]);
    ss.levels[0].stat_interpolation = vec![1, 1, 1];
    ss.levels[0].values = vec![100.0, 1.0, 20.0];
    let global_db = json!([{"type": "GlobalEffect", "effectType": "GlobalDB"}]);
    ss.stat_map.insert(
        "grant_onslaught".to_owned(),
        mapping_entry("Onslaught", "FLAG", &json!(true), 0, &global_db)?,
    );
    ss.stat_map.insert(
        "grant_arcane_surge_damage".to_owned(),
        mapping_entry("ArcaneSurgeDamage", "MAX", &Value::Null, 0, &global_db)?,
    );

    let spec = Spec {
        config: &[r#"<Input name="buffArcaneSurge" boolean="true"/>"#],
        groups: r#"<Skill enabled="true" mainActiveSkill="1" slot="">
            <Gem nameSpec="BuffCarrier" skillId="BuffCarrier" level="1" quality="0" enabled="true" count="1"/>
        </Skill>"#,
        ..Spec::default()
    };
    let out = eval_bundle(&spec, &[START_NODE], &bundle, false)?;
    assert!((out.stat("MovementSpeedMod") - 1.2).abs() < 1e-6);
    assert!((out.stat("Speed") - 1.4).abs() < 1e-6);
    assert!((out.stat("FireHitAverage") - 120.0).abs() < 1e-6);
    Ok(())
}
