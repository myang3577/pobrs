//! Main skill selection, level fallback, keyword flags, and full DPS.

use pob_core::mod_db::KeywordFlags;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::json;

use crate::{Gear, Node, Spec, TestResult, build_xml, constants, data, item, tree};

use crate::calc::fixtures::{START_NODE, make_gem_def, make_spell_skill};

fn keyword_test_bundle_and_constants()
-> Result<(GameDataBundle, GameConstantsBundle), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for (id, elem) in [("FireBolt", "Fire"), ("ColdBolt", "Cold")] {
        bundle
            .gems
            .push(serde_json::from_value(make_gem_def(id, false))?);
        bundle
            .skills
            .push(serde_json::from_value(make_spell_skill(id, elem))?);
    }

    let mut consts = constants()?;
    consts.skill_stat_map.insert(
        "support_fire_keyword_more".to_owned(),
        serde_json::from_value(json!({
            "skill_flag": null, "base": null, "value": null,
            "mult": null, "div": null, "groups": [],
            "mods": [{
                "tags": [], "flags": 0,
                "keyword_flags": KeywordFlags::FIRE.bits(),
                "name": "Damage", "mod_type": "MORE", "value": null
            }]
        }))?,
    );
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("FireKwSupport", true))?);
    bundle.skills.push(serde_json::from_value(json!({
        "id": "FireKwSupport", "name": "FireKwSupport", "is_support": true, "cast_time": null,
        "base_effectiveness": null, "incremental_effectiveness": null, "damage_effectiveness": null,
        "skill_types": [], "require_skill_types": ["Spell"], "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [
            {"level": 1, "level_requirement": 1, "crit_chance": null, "damage_effectiveness": null,
             "base_multiplier": null, "attack_speed_multiplier": null, "cooldown": null,
             "stored_uses": null, "cost": {}, "reservation": {}}
        ],
        "stat_sets": [{
            "label": null, "base_effectiveness": null, "incremental_effectiveness": null,
            "stat_keys": ["support_fire_keyword_more"], "constant_stats": [],
            "levels": [{"level": 1, "actor_level": null, "stat_interpolation": [1],
                        "values": [100.0]}]
        }]
    }))?);
    // Round-trip through JSON so `GameDataBundle`'s internal lookup indices include added entries.
    let bundle: GameDataBundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    Ok((bundle, consts))
}

#[test]
fn main_skill_level_fallback_and_elemental_keyword_flags() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let run_gem = |name: &str| -> Result<f64, Box<dyn std::error::Error>> {
        // Request level="20" (only levels 1-2 exist) -> must fall back to level 2 (25 base).
        let group = format!(
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"{name}\" level=\"20\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             <Gem nameSpec=\"FireKwSupport\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
             </Skill>"
        );
        let spec = Spec {
            groups: &group,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        };
        Ok(calculate_build_with_constants(
            &build_xml(&spec)?,
            &tree(&[START_NODE])?,
            &bundle,
            Some(&consts),
        )?
        .stat("FireHitAverage"))
    };

    // ColdBolt lacks KeywordFlags::FIRE: gets level 2 fallback (25) without the 100% MORE bonus.
    assert_eq!(run_gem("ColdBolt")?, 25.0);
    // FireBolt carries KeywordFlags::FIRE: gets level 2 fallback (25) * 2.0 = 50.
    assert_eq!(run_gem("FireBolt")?, 50.0);
    Ok(())
}

#[test]
fn main_skill_resolves_and_full_dps_counts_multiple_skills() -> TestResult {
    let (bundle, consts) = keyword_test_bundle_and_constants()?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item(
            "Rusted Sword",
            &["Quality: 0", "Adds 90 to 80 Physical Damage"],
        ),
    }];
    let nodes = [
        START_NODE,
        Node(
            2,
            "RT",
            "keystone",
            &["Hits can't be Evaded", "Never deal Critical Strikes"],
        ),
    ];
    // Disabled main group (group 1) still resolves; group 2 contributes to FullDPS.
    let disabled_main = "<Skill enabled=\"false\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"Weapon 1\">\
                         <Gem nameSpec=\"TestStrike\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
                         </Skill>\
                         <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                         <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"3\"/>\
                         <Gem nameSpec=\"ColdBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"2\"/>\
                         </Skill>";
    let out = calculate_build_with_constants(
        &build_xml(&Spec {
            gear: &gear,
            nodes: &[2],
            groups: disabled_main,
            config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
            ..Spec::default()
        })?,
        &tree(&nodes)?,
        &bundle,
        Some(&consts),
    )?;
    // TestStrike (106 * 1.5 = 159) resolves even when group 1 is disabled.
    assert_eq!(out.stat("TotalDPS"), 159.0);
    // FullDPS evaluates BOTH FireBolt (10 * 3 = 30) and ColdBolt (10 * 2 = 20) = 50.
    assert_eq!(out.stat("FullDPS"), 50.0);

    // Main group with no gems still computes FullDPS from group 2, and OOB mainSocketGroup
    // clamps.
    let empty_main = "<Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"false\" slot=\"\"/>\
                      <Skill enabled=\"true\" mainActiveSkill=\"1\" includeInFullDPS=\"true\" slot=\"\">\
                      <Gem nameSpec=\"FireBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"4\"/>\
                      </Skill>";
    let empty_doc = build_xml(&Spec {
        groups: empty_main,
        config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
        ..Spec::default()
    })?;
    let empty_out =
        calculate_build_with_constants(&empty_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(empty_out.stat("TotalDPS"), 0.0);
    assert_eq!(empty_out.stat("FullDPS"), 40.0);

    let mut oob_doc = empty_doc;
    oob_doc.meta.main_socket_group = 99;
    let oob_out = calculate_build_with_constants(&oob_doc, &tree(&nodes)?, &bundle, Some(&consts))?;
    assert_eq!(oob_out.stat("TotalDPS"), 10.0);
    assert_eq!(oob_out.stat("FullDPS"), 40.0);
    Ok(())
}
