//! Saved selections for main, support-granted, and minion skill stat sets.

use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::{Poe2GameData, with_granted_groups};
use serde_json::{Value, json};

use crate::common::{build_inputs, fire_spell, skill_def, standard_constants};
use crate::skills::minions::summoned::minion_data;

fn repair(data: &Value, slots: &str) -> Result<BuildDocument, String> {
    let (doc, tree, data) = build_inputs(data, "", "", slots, "")?;
    let parser = pob_poe2::mod_parser::ModParser::from_tree(&data, &tree);
    let game = Poe2GameData {
        tree: &tree,
        data: &data,
        constants: &standard_constants()?,
        parser: &parser,
        conquest_source: None,
    };
    let fixed = with_granted_groups(&doc, &game)
        .map_err(|e| e.to_string())?
        .ok_or("expected repaired stat sets")?;
    assert!(
        with_granted_groups(&fixed, &game)
            .map_err(|e| e.to_string())?
            .is_none()
    );
    Ok(fixed)
}

#[test]
fn missing_main_and_support_granted_sets_reset_independently() -> Result<(), String> {
    let mut spark = fire_spell("SparkPlayer", 100.0, 100.0);
    let second = spark["stat_sets"][0].clone();
    spark["stat_sets"]
        .as_array_mut()
        .ok_or("Spark stat sets")?
        .push(second);
    let mut support = skill_def("SupportChargedSparks", None, &[], &[], &json!([]));
    support["is_support"] = json!(true);
    let mut triggered = fire_spell("TriggeredEmpoweredSparkPlayer", 100.0, 100.0);
    triggered["skill_types"] = json!(["Spell", "Damage", "SkillGrantedBySupport", "Triggered"]);
    let data = json!({
        "skills": [spark, support, triggered],
        "gems": [{
            "id": "G/SupportChargedSparks", "name": "Charged Sparks",
            "granted_effect_id": "SupportChargedSparks", "is_support": true,
            "natural_max_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "additional_granted_effect_ids": ["TriggeredEmpoweredSparkPlayer"],
            "secondary_granted_effect_id": null, "tags": []
        }]
    });
    let slots = r#"<Skill enabled="true">
      <Gem nameSpec="Spark" skillId="SparkPlayer" level="1" enabled="true">
        <StatSetIndex grantedEffect="SparkPlayer" index="2"/>
        <StatSetCalcsIndex grantedEffect="SparkPlayer" index="3"/>
      </Gem>
      <Gem nameSpec="Charged Sparks" skillId="SupportChargedSparks" level="1" enabled="true">
        <StatSetIndex grantedEffect="TriggeredEmpoweredSparkPlayer" index="2"/>
      </Gem>
    </Skill>"#;
    let fixed = repair(&data, slots)?;
    let gems = &fixed.skill_sets[0].groups[0].gems;
    assert_eq!(gems[0].stat_set_indexes.get("SparkPlayer"), Some(&2));
    assert_eq!(gems[0].calcs.stat_set_indexes.get("SparkPlayer"), Some(&1));
    assert_eq!(
        gems[1]
            .stat_set_indexes
            .get("TriggeredEmpoweredSparkPlayer"),
        Some(&1)
    );
    Ok(())
}

#[test]
fn missing_minion_set_keeps_the_other_views_valid_choice() -> Result<(), String> {
    let mut data = minion_data();
    let skills = data["skills"].as_array_mut().ok_or("minion skills")?;
    let slam = skills
        .iter_mut()
        .find(|skill| skill["id"] == "Slam")
        .ok_or("Slam")?;
    let sets = slam["stat_sets"].as_array_mut().ok_or("Slam stat sets")?;
    let mut explosion = sets[0].clone();
    explosion["label"] = json!("Explosion");
    sets.push(explosion);
    let slots = r#"<Skill enabled="true">
      <Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"
           skillMinionSkill="2" skillMinionSkillCalcs="2">
        <MinionSkillIndexLookup grantedEffect="SummonTest">
          <MinionSkillIndexMap skillIndex="2" statSetIndex="2"/>
        </MinionSkillIndexLookup>
        <MinionSkillIndexLookupCalcs grantedEffect="SummonTest">
          <MinionSkillIndexMap skillIndex="2" statSetIndex="4"/>
        </MinionSkillIndexLookupCalcs>
      </Gem>
    </Skill>"#;
    let fixed = repair(&data, slots)?;
    let gem = &fixed.skill_sets[0].groups[0].gems[0];
    assert_eq!(gem.minion.stat_set("SummonTest", 2), Some(2));
    assert_eq!(gem.calcs.minion.stat_set("SummonTest", 2), Some(1));
    Ok(())
}
