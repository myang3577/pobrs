//! Selected part of a multi-part skill (`skillPart`) and `SkillPart` tag gating.

use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::calculate_build_with_constants;
use serde_json::{Value, json};

use crate::calc::fixtures::{
    START_NODE, SkillSpec, assert_close, eval, group, make_gem_def, make_spell_skill,
    make_spell_support, mapping_entry, set_skill_data, with_skills,
};
use crate::{Spec, TestResult, build_xml, constants, data, tree};

/// A fire spell with `part_count` parts, and a support with a 100% more damage modifier that
/// carries the given `SkillPart` tag.
fn bundle(part_count: u32, tag: &Value) -> Result<(GameDataBundle, GameConstantsBundle), String> {
    let err = |e: serde_json::Error| e.to_string();
    let mut bundle = data().map_err(|e| e.to_string())?;
    let mut skill = make_spell_skill("PartBolt", "Fire");
    skill["part_count"] = json!(part_count);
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

fn fire_average(part_count: u32, tag: &Value, gem_attrs: &str) -> Result<f64, String> {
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
    calculate_build_with_constants(&doc, &tree, &bundle, Some(&consts))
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

#[test]
fn lycia_scales_self_cast_channelling_by_pact_uptime() -> TestResult {
    let mut channel = SkillSpec::spell("Channel", "channel_damage", [100.0, 100.0], "FireMax");
    channel.types = &["Spell", "Damage", "Channel"];
    let pact = SkillSpec::spell(
        "PactOfLycia",
        "pact_casts",
        [3.0, 3.0],
        "LyciaEmpoweredSpells",
    );
    let mut bundle = with_skills(&[channel, pact])?;
    let pact = bundle.skills.last_mut().ok_or("missing Lycia skill")?;
    pact.levels[0].cooldown = Some(5.0);
    pact.levels[0].stored_uses = Some(1);
    let damage = mapping_entry(
        "LyciaPactDamage",
        "LIST",
        &json!({"mod": {"name": "Damage", "mod_type": "MORE", "value": 40,
            "flags": 0, "keyword_flags": 0, "tags": []}}),
        0,
        &json!([]),
    )?;
    pact.stat_sets[0]
        .stat_map
        .get_mut("pact_casts")
        .ok_or("missing pact stat")?
        .mods
        .extend(damage.mods);

    let plain = group(&["Channel"]);
    let enabled = format!("{plain}{}", group(&["PactOfLycia"]));
    let zero_resist = r#"<Input name="enemyFireResist" number="0"/>"#;
    let normal = eval(&bundle, &plain, &[START_NODE], &[zero_resist])?;
    let average = eval(&bundle, &enabled, &[START_NODE], &[zero_resist])?;
    let maximum = eval(
        &bundle,
        &enabled,
        &[START_NODE],
        &[zero_resist, r#"<Input name="pactMode" string="MAX"/>"#],
    )?;
    assert!(!normal.stats.contains_key("LyciaEmpoweredCount"));
    assert_eq!(average.stat("LyciaEmpoweredCount"), 3.0);
    let uptime = 3.0 / (average.stat("PactOfLyciaCooldown") + 1.0);
    assert_close(average.stat("LyciaUpTimeRatio"), uptime * 100.0);
    assert_eq!(
        average.stat("FireHitAverage"),
        (100.0 * (1.0 + 0.4 * uptime)).round() / 2.0
    );
    assert_eq!(
        maximum.stat("FireHitAverage"),
        normal.stat("FireHitAverage") * 1.4
    );
    Ok(())
}

#[test]
fn spark_maximum_hits_follow_duration() -> TestResult {
    let spark = SkillSpec::spell("SparkAltX", "spark_damage", [100.0, 100.0], "LightningMax");
    let mut bundle = with_skills(&[spark])?;
    bundle
        .skills
        .last_mut()
        .ok_or("missing Spark skill")?
        .part_count = 2;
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
