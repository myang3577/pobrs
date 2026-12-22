//! Selected part of a multi-part skill (`skillPart`) and `SkillPart` tag gating.

use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillPartDef};
use pob_poe1::calc::calculate_build;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, assert_close, eval, group, make_gem_def, make_spell_skill,
    make_spell_support, set_skill_data, with_skills,
};
use crate::{Spec, TestResult, build_xml, constants, data, tree};

/// A fire spell with `part_count` parts, and a support with a 100% more damage modifier that
/// carries the given `SkillPart` tag.
fn bundle(part_count: usize, tag: &Value) -> Result<(GameDataBundle, Poe1Constants), String> {
    let err = |e: serde_json::Error| e.to_string();
    let mut bundle = data().map_err(|e| e.to_string())?;
    let mut skill = make_spell_skill("PartBolt", "Fire");
    skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); part_count]);
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("PartBolt", false)).map_err(err)?);
    bundle
        .skills
        .push(serde_json::from_value(skill).map_err(err)?);
    bundle
        .gems
        .push(serde_json::from_value(make_gem_def("PartSupport", true)).map_err(err)?);
    bundle.skills.push(
        serde_json::from_value(make_spell_support("PartSupport", "support_part_more"))
            .map_err(err)?,
    );
    let mut consts = constants().map_err(|e| e.to_string())?;
    consts.skill_stat_map.insert(
        "support_part_more".to_owned(),
        serde_json::from_value(json!({
            "skill_flag": null, "base": null, "value": null, "mult": null, "div": null,
            "groups": [],
            "mods": [{"tags": [tag], "flags": 0, "keyword_flags": 0,
                      "name": "Damage", "mod_type": "MORE", "value": null}]
        }))
        .map_err(err)?,
    );
    // Round-trip through JSON so the bundle indices include the added entries.
    let bundle = serde_json::to_value(&bundle)
        .and_then(serde_json::from_value)
        .map_err(err)?;
    Ok((bundle, consts))
}

fn fire_average(part_count: usize, tag: &Value, gem_attrs: &str) -> Result<f64, String> {
    let (bundle, consts) = bundle(part_count, tag)?;
    let group = format!(
        "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
         <Gem nameSpec=\"PartBolt\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" \
         {gem_attrs}/>\
         <Gem nameSpec=\"PartSupport\" level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\"/>\
         </Skill>"
    );
    let spec = Spec {
        groups: &group,
        config: &[r#"<Input name="enemyFireResist" number="0"/>"#],
        ..Spec::default()
    };
    let doc = build_xml(&spec).map_err(|e| e.to_string())?;
    let tree = tree(&[START_NODE]).map_err(|e| e.to_string())?;
    calculate_build(&doc, &tree, &bundle, &consts, crate::parser())
        .map(|out| out.stat("FireHitAverage"))
        .map_err(|e| e.to_string())
}

#[test]
fn selected_part_gates_skill_part_tags() -> TestResult {
    let part_two = json!({"type": "SkillPart", "skillPart": 2});
    // Part 1 is the default, so a part 2 modifier does not apply.
    assert_eq!(fire_average(3, &part_two, "")?, 10.0);
    assert_eq!(fire_average(3, &part_two, r#"skillPart="1""#)?, 10.0);
    assert_eq!(fire_average(3, &part_two, r#"skillPart="2""#)?, 20.0);
    // A part above the part count clamps to the last part.
    let part_three = json!({"type": "SkillPart", "skillPartList": [3]});
    assert_eq!(fire_average(3, &part_three, r#"skillPart="9""#)?, 20.0);
    Ok(())
}

#[test]
fn single_part_skill_has_no_part() -> TestResult {
    // Upstream leaves `skillPart` unset below two parts: positive tags fail, negated tags match.
    let part_one = json!({"type": "SkillPart", "skillPart": 1});
    let not_part_one = json!({"type": "SkillPart", "skillPart": 1, "neg": true});
    for parts in [0, 1] {
        assert_eq!(fire_average(parts, &part_one, r#"skillPart="1""#)?, 10.0);
        assert_eq!(
            fire_average(parts, &not_part_one, r#"skillPart="1""#)?,
            20.0
        );
    }
    Ok(())
}

/// The line under the Full DPS row of the only skill of `group`.
fn full_dps_part_line(bundle: &GameDataBundle, group: &str) -> Result<Option<String>, String> {
    let out = eval(bundle, group, &[START_NODE], &[]).map_err(|e| e.to_string())?;
    let part = out.full_dps_parts.first().ok_or("no Full DPS row")?;
    Ok(part.skill_part.clone())
}

#[test]
fn full_dps_shows_the_selected_part_under_the_skill() -> TestResult {
    // `Calcs.lua:262` and `Build.lua:2421`: the row of the skill has the line `skillPartName`.
    let bolt = SkillSpec::spell("NamedPartBolt", "bolt_damage", [100.0, 100.0], "FireMax");
    let mut bundle = with_skills(&[bolt])?;
    let single = group(&["NamedPartBolt"]).replace("<Skill ", r#"<Skill includeInFullDPS="true" "#);
    assert_eq!(full_dps_part_line(&bundle, &single)?, None);
    let parts = ["Single Projectile", "All Projectiles"].map(|name| SkillPartDef {
        name: name.to_owned(),
        ..SkillPartDef::default()
    });
    bundle.skills.last_mut().ok_or("missing the skill")?.parts = parts.to_vec();
    let second = single.replace("count=\"1\"", "count=\"1\" skillPart=\"2\"");
    let line = |group: &str| full_dps_part_line(&bundle, group);
    assert_eq!(line(&single)?.as_deref(), Some("Single Projectile"));
    assert_eq!(line(&second)?.as_deref(), Some("All Projectiles"));
    Ok(())
}

#[test]
fn spark_maximum_hits_follow_duration() -> TestResult {
    let spark = SkillSpec::spell("SparkAltX", "spark_damage", [100.0, 100.0], "LightningMax");
    let mut bundle = with_skills(&[spark])?;
    bundle.skills.last_mut().ok_or("missing Spark skill")?.parts = vec![SkillPartDef::default(); 2];
    set_skill_data(&mut bundle, "SparkAltX", "duration", &json!(2.0))?;
    let single = group(&["SparkAltX"]);
    let multiple = single.replace("count=\"1\"", "count=\"1\" skillPart=\"2\"");
    let baseline = eval(&bundle, &single, &[START_NODE], &[])?;
    let maximum = eval(&bundle, &multiple, &[START_NODE], &[])?;
    assert_eq!(maximum.stat("SkillDPSMultiplier"), 4.0);
    assert_close(maximum.stat("AverageHit"), baseline.stat("AverageHit"));
    assert_close(maximum.stat("TotalDPS"), baseline.stat("TotalDPS") * 4.0);
    Ok(())
}

#[test]
fn eccentric_tendrils_average_normal_and_stronger_pulses() -> TestResult {
    let id = "LightningTendrilsAltX";
    let tendrils = SkillSpec::spell(id, "tendrils_damage", [100.0, 100.0], "LightningMax");
    let mut bundle = with_skills(&[tendrils])?;
    let skill = bundle.skills.last_mut().ok_or("missing Tendrils skill")?;
    skill.parts = vec![SkillPartDef::default(); 3];
    let data = |key: &str, value: f64| {
        json!({"name": "SkillData", "mod_type": "LIST", "value": {"key": key, "value": value},
            "flags": 0, "keyword_flags": 0, "tags": []})
    };
    skill.base_mods = serde_json::from_value(json!([
        data("pulseInterval", 5.0),
        data("pulseDamage", 500.0)
    ]))?;
    let part =
        |n: u32| group(&[id]).replace("count=\"1\"", &format!("count=\"1\" skillPart=\"{n}\""));
    let [average, normal, stronger] =
        [part(1), part(2), part(3)].map(|groups| eval(&bundle, &groups, &[START_NODE], &[]));
    let (average, normal, stronger) = (average?, normal?, stronger?);
    // Part 2 keeps four normal pulses of five, part 3 keeps the fifth, stronger pulse.
    assert_close(normal.stat("TotalDPS"), stronger.stat("TotalDPS") * 4.0);
    assert_close(normal.stat("AverageHit"), stronger.stat("AverageHit"));
    // Part 1 averages the pulses: four normal hits and one guaranteed critical hit for 500% more.
    let (pre, chance, multi) = (
        average.stat("PreEffectiveCritChance") / 100.0,
        average.stat("CritChance") / 100.0,
        average.stat("CritMultiplier"),
    );
    let more =
        (4.0 * (1.0 + pre * (multi - 1.0)) + 6.0 * multi) / (5.0 * (1.0 + chance * (multi - 1.0)));
    let ratio = average.stat("AverageHit") / normal.stat("AverageHit");
    assert!((ratio - more).abs() < 0.01, "expected {more}, got {ratio}");
    Ok(())
}

fn concoction_bundle() -> Result<(GameDataBundle, Poe1Constants), Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    crate::calc::skill_fixtures::add_divine_life_flask(&mut bundle)?;
    let mut skill = crate::calc::skill_fixtures::test_attack_skill(
        "PoisonousConcoctionAltX",
        &[
            "Attack",
            "RangedAttack",
            "Area",
            "Chaos",
            "Damage",
            "Projectile",
        ],
        &[
            "attack_minimum_added_chaos_damage",
            "attack_maximum_added_chaos_damage",
            "flask_throw_added_chaos_damage_%_of_flask_life_to_recover",
        ],
        &[100.0, 200.0, 20.0],
    );
    skill["name"] = json!("Poisonous Concoction of Bouncing");
    skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 2]);
    skill["levels"][0]["base_multiplier"] = json!(1.0);
    skill["stat_sets"][0]["constant_stats"] =
        json!([{"key": "base_chance_to_poison_on_hit_%", "value": 100.0}]);
    skill["stat_sets"][0]["stat_map"] = json!({
        "flask_throw_added_chaos_damage_%_of_flask_life_to_recover": {
            "skill_flag": null, "base": null, "value": null, "mult": null, "div": null,
            "groups": [],
            "mods": [{
                "name": "ChaosPerLifeFlaskPercent",
                "mod_type": "BASE",
                "value": null,
                "flags": 0,
                "keyword_flags": 0,
                "tags": [{"type": "SkillPart", "skillPart": 2}]
            }]
        }
    });
    bundle.gems.push(serde_json::from_value(make_gem_def(
        "PoisonousConcoctionAltX",
        false,
    ))?);
    bundle.skills.push(serde_json::from_value(skill)?);
    let mut consts = constants()?;
    for (stat, name) in [
        ("attack_minimum_added_chaos_damage", "ChaosMin"),
        ("attack_maximum_added_chaos_damage", "ChaosMax"),
        ("base_chance_to_poison_on_hit_%", "PoisonChance"),
    ] {
        consts.skill_stat_map.insert(
            stat.to_owned(),
            serde_json::from_value(json!({
                "skill_flag": null, "base": null, "value": null, "mult": null, "div": null,
                "groups": [],
                "mods": [{"name": name, "mod_type": "BASE", "value": null, "flags": 0, "keyword_flags": 0, "tags": []}]
            }))?,
        );
    }
    let bundle = serde_json::from_value(serde_json::to_value(&bundle)?)?;
    Ok((bundle, consts))
}

#[test]
fn concoction_adds_life_flask_chaos_damage_only_on_part_two_with_flask() -> TestResult {
    let (bundle, consts) = concoction_bundle()?;
    let flask_gear = [crate::Gear {
        slot: "Flask 1",
        text: "Rarity: MAGIC\nDivine Life Flask\nQuality: 20\nImplicits: 0\n65% increased Amount Recovered\n"
            .to_owned(),
    }];
    let eval_part = |part: u32, gear: &[crate::Gear]| -> Result<_, Box<dyn std::error::Error>> {
        let groups = format!(
            "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
             <Gem nameSpec=\"PoisonousConcoctionAltX\" skillId=\"PoisonousConcoctionAltX\" \
             level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" skillPart=\"{part}\"/>\
             </Skill>"
        );
        let doc = build_xml(&Spec {
            gear,
            groups: &groups,
            config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
            ..Spec::default()
        })?;
        Ok(calculate_build(
            &doc,
            &tree(&[START_NODE])?,
            &bundle,
            &consts,
            crate::parser(),
        )?)
    };
    // Divine Life Flask: 2400 * 1.20 * 1.65 = 4752; 20% = 950.4 added chaos.
    let part2 = eval_part(2, &flask_gear)?;
    assert_close(part2.stat("MainHand.ChaosMinBase"), 100.0 + 950.4);
    assert_close(part2.stat("MainHand.ChaosMaxBase"), 200.0 + 950.4);
    // Part 1 ("No Flask") and absent life flask contribute 0.
    let part1 = eval_part(1, &flask_gear)?;
    assert_close(part1.stat("MainHand.ChaosMinBase"), 100.0);
    assert_close(part1.stat("MainHand.ChaosMaxBase"), 200.0);
    let no_flask = eval_part(2, &[])?;
    assert_close(no_flask.stat("MainHand.ChaosMinBase"), 100.0);
    assert_close(no_flask.stat("MainHand.ChaosMaxBase"), 200.0);
    assert!(part2.stat("PoisonDPS") > part1.stat("PoisonDPS"));
    Ok(())
}

#[test]
fn concoction_excludes_hybrid_flask_life_recovery() -> TestResult {
    let (mut bundle, consts) = concoction_bundle()?;
    let mut hybrid = crate::base_json("Hallowed Hybrid Flask", "Flask", &json!(null), &json!(null));
    hybrid["flask"] = json!({
        "life": 1740.0,
        "mana": 480.0,
        "duration": 5.0,
        "charges_used": 20.0,
        "charges_max": 40.0,
        "buff": []
    });
    bundle.bases.push(serde_json::from_value(hybrid)?);
    let hybrid_gear = [crate::Gear {
        slot: "Flask 1",
        text: "Rarity: NORMAL\nHallowed Hybrid Flask\nQuality: 20\nImplicits: 0\n".to_owned(),
    }];
    let groups = "<Skill enabled=\"true\" mainActiveSkill=\"1\" slot=\"\">\
                  <Gem nameSpec=\"PoisonousConcoctionAltX\" skillId=\"PoisonousConcoctionAltX\" \
                  level=\"1\" quality=\"0\" enabled=\"true\" count=\"1\" skillPart=\"2\"/>\
                  </Skill>";
    let doc = build_xml(&Spec {
        gear: &hybrid_gear,
        groups,
        config: &[r#"<Input name="enemyChaosResist" number="0"/>"#],
        ..Spec::default()
    })?;
    let out = calculate_build(
        &doc,
        &tree(&[START_NODE])?,
        &bundle,
        &consts,
        crate::parser(),
    )?;
    assert_close(out.stat("MainHand.ChaosMinBase"), 100.0);
    assert_close(out.stat("MainHand.ChaosMaxBase"), 200.0);
    assert_eq!(out.stat("LifeFlaskRecovery"), 0.0);
    Ok(())
}
