//! Regression tests for the `PoE` 1 P2 findings of `rev-phase4-wave14`.

use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::game_data::QualityStatDef;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use super::buffs::{
    SkillSpec, add_skill, enable_determination_stat_map, eval_bundle, mapping_entry,
};
use crate::{Gear, Node, START, Spec, TestResult, base_json, data};

const START_NODE: Node = Node(START, "Marauder", "class_start", &[]);

fn gem(name: &str) -> String {
    format!(
        "<Gem nameSpec=\"{name}\" skillId=\"{name}\" level=\"1\" quality=\"0\" enabled=\"true\" \
         count=\"1\"/>"
    )
}

fn group(gems: &[&str]) -> String {
    let gems: String = gems.iter().map(|name| gem(name)).collect();
    format!("<Skill enabled=\"true\" slot=\"\">{gems}</Skill>")
}

fn eval(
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
    eval_bundle(&spec, nodes, bundle, true)
}

fn with_skills(skills: &[SkillSpec<'_>]) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for spec in skills {
        add_skill(&mut bundle, spec)?;
    }
    Ok(bundle)
}

fn aura_spec<'a>(id: &'a str, stat: &'a str, value: f64, mod_name: &'a str) -> SkillSpec<'a> {
    SkillSpec {
        types: &["Aura", "Spell"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Aura"}]),
        ..SkillSpec::spell(id, stat, [value, value], mod_name)
    }
}

/// A support that gives its spell `SkillData` `key`.
fn skill_data_support(
    id: &'static str,
    key: &str,
) -> Result<SkillSpec<'static>, serde_json::Error> {
    let value = json!({"key": key, "value": true});
    // The tag list of the mapping stays empty: the data belongs to the linked skill itself.
    mapping_entry("SkillData", "LIST", &value, 0, &json!([]))?;
    Ok(SkillSpec {
        mod_val: value,
        ..SkillSpec::support(
            id,
            &["Spell"],
            "skill_data_stat",
            [1.0, 1.0],
            "SkillData",
            "LIST",
        )
    })
}

fn chilling_area() -> SkillSpec<'static> {
    SkillSpec {
        types: &["Spell", "ChillingArea"],
        ..SkillSpec::spell("TestChillArea", "dummy_stat", [1.0, 1.0], "Armour")
    }
}

#[test]
fn p2_2_buffs_scale_the_chill_of_chilling_areas() -> TestResult {
    let bundle = with_skills(&[
        chilling_area(),
        aura_spec(
            "ChillEffectAura",
            "chill_effect_stat",
            50.0,
            "EnemyChillEffect",
        ),
    ])?;
    let mut value = serde_json::to_value(&bundle)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let aura = skills
        .iter_mut()
        .find(|skill| skill["id"] == "ChillEffectAura")
        .ok_or("missing aura")?;
    aura["stat_sets"][0]["stat_map"]["chill_effect_stat"]["mods"][0]["mod_type"] = json!("INC");
    let bundle: GameDataBundle = serde_json::from_value(value)?;
    let chill = |groups: &str| -> Result<f64, Box<dyn std::error::Error>> {
        Ok(eval(&bundle, groups, &[START_NODE], &[])?.stat("CurrentChill"))
    };
    assert_eq!(chill(&group(&["TestChillArea"]))?, 10.0);
    let both = format!(
        "{}{}",
        group(&["TestChillArea"]),
        group(&["ChillEffectAura"])
    );
    assert_eq!(chill(&both)?, 15.0);
    Ok(())
}

fn cold_hit(
    bundle: &GameDataBundle,
    groups: &[&[&str]],
) -> Result<f64, Box<dyn std::error::Error>> {
    let groups: String = groups.iter().map(|gems| group(gems)).collect();
    Ok(eval(bundle, &groups, &[START_NODE], &[])?.stat("ColdHitAverage"))
}

fn bonechill_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let skitterbots = SkillSpec {
        types: &["Aura", "Spell"],
        ..SkillSpec::spell("Summon Skitterbots", "dummy_stat", [1.0, 1.0], "Armour")
    };
    let cold = SkillSpec::spell(
        "ColdSpell",
        "spell_minimum_base_cold_damage",
        [100.0, 100.0],
        "ColdMin",
    );
    let mut bundle = with_skills(&[skitterbots, cold])?;
    let support = skill_data_support("BonechillSupport", "supportBonechill")?;
    add_skill(&mut bundle, &support)?;
    Ok(bundle)
}

#[test]
fn p2_1_bonechill_needs_a_guaranteed_bonechill_chill_source() -> TestResult {
    let bundle = bonechill_bundle()?;
    let plain = cold_hit(&bundle, &[&["ColdSpell"], &["Summon Skitterbots"]])?;
    assert!(plain > 0.0);
    // The chill of the Skitterbots has no Bonechill, so the hit gets no cold damage taken.
    let hit_only = cold_hit(
        &bundle,
        &[&["ColdSpell", "BonechillSupport"], &["Summon Skitterbots"]],
    )?;
    assert_eq!(hit_only, plain);
    let both = cold_hit(
        &bundle,
        &[
            &["ColdSpell", "BonechillSupport"],
            &["Summon Skitterbots", "BonechillSupport"],
        ],
    )?;
    // 10% cold damage taken; damage rounding keeps the ratio from being exact.
    assert!(
        (1.05..1.15).contains(&(both / plain)),
        "ratio {}",
        both / plain
    );
    Ok(())
}

fn buff_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let buff = |id| SkillSpec {
        types: &["Buff", "Spell"],
        tags: json!([{"type": "GlobalEffect", "effectType": "Buff"}]),
        ..SkillSpec::spell(id, "buff_stat", [5.0, 5.0], "Evasion")
    };
    let mut bundle = with_skills(&[buff("RegularBuff"), buff("BloodRageLike")])?;
    let mut value = serde_json::to_value(&bundle)?;
    let skills = value["skills"].as_array_mut().ok_or("missing skills")?;
    let skill = skills
        .iter_mut()
        .find(|skill| skill["id"] == "BloodRageLike")
        .ok_or("missing buff")?;
    let set = &mut skill["stat_sets"][0];
    set["stat_keys"] = json!(["buff_stat", "not_a_buff_stat"]);
    set["levels"][0]["stat_interpolation"] = json!([1, 1]);
    set["levels"][0]["values"] = json!([5.0, 1.0]);
    set["stat_map"]["not_a_buff_stat"] = serde_json::to_value(mapping_entry(
        "SkillData",
        "LIST",
        &json!({"key": "thisIsNotABuff", "value": true}),
        0,
        &json!([]),
    )?)?;
    bundle = serde_json::from_value(value)?;
    Ok(bundle)
}

#[test]
fn p2_3_buffs_of_skills_that_are_not_buffs_do_not_count_for_buff_on_you() -> TestResult {
    let bundle = buff_bundle()?;
    let node = Node(2, "PerBuff", "notable", &["+10 to Armour per Buff on you"]);
    let armour = |groups: &[&[&str]]| -> Result<f64, Box<dyn std::error::Error>> {
        let groups: String = groups.iter().map(|gems| group(gems)).collect();
        Ok(eval(
            &bundle,
            &groups,
            &[START_NODE, Node(node.0, node.1, node.2, node.3)],
            &[],
        )?
        .stat("Armour"))
    };
    let plain = armour(&[])?;
    assert_eq!(armour(&[&["RegularBuff"]])?, plain + 10.0);
    // The buff still applies; only its count differs.
    assert_eq!(armour(&[&["BloodRageLike"]])?, plain);
    assert_eq!(
        armour(&[&["RegularBuff"], &["BloodRageLike"]])?,
        plain + 10.0
    );
    Ok(())
}

fn gloves_bundle() -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    enable_determination_stat_map(&mut bundle)?;
    let det = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "Determination")
        .ok_or("missing Determination")?;
    det.quality_stats.push(QualityStatDef {
        stat: "aura_effect_+%".to_owned(),
        per_quality: 2.5,
        stat_set_indexes: Vec::new(),
    });
    bundle.bases.push(serde_json::from_value(base_json(
        "Test Gloves",
        "Gloves",
        &Value::Null,
        &Value::Null,
    ))?);
    Ok(bundle)
}

fn determination_armour(mod_line: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Gloves",
        text: format!(
            "Rarity: RARE\nTest Item\nTest Gloves\nSockets: R-G-B\nItem Level: 80\nImplicits: 0\n{mod_line}"
        ),
    }];
    let groups = "<Skill enabled=\"true\" slot=\"Gloves\"><Gem nameSpec=\"Determination\" \
        skillId=\"Determination\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/></Skill>";
    let spec = Spec {
        gear: &gear,
        groups,
        ..Spec::default()
    };
    Ok(eval_bundle(&spec, &[START_NODE], &gloves_bundle()?, true)?.stat("Armour"))
}

#[test]
fn p2_4_socket_colour_quality_always_applies_with_the_item_flag() -> TestResult {
    // The gem has no colour, so its socket never matches.
    assert_eq!(determination_armour("+10 to maximum Life")?, 100.0);
    // 10% matching socket quality x 2.5% aura effect per quality.
    let flagged = "Gems Socketed always have the Quality bonus from Socket Colour";
    assert_eq!(determination_armour(flagged)?, 125.0);
    Ok(())
}
