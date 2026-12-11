//! Supports that change the attribute requirements of gems or read stats of the character.

use crate::calc::fixtures::{START_NODE, SkillSpec, eval_bundle, group, with_skills};
use crate::calc::skill_fixtures::eval_in_plate_vest;
use crate::{Gear, Spec, TestResult, item};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn a_support_of_an_item_raises_the_attribute_requirements_of_gems() -> TestResult {
    let mut bundle = with_skills(&[SkillSpec::support(
        "Tax",
        &[],
        "tax",
        [100.0, 100.0],
        "GlobalAttributeRequirements",
        "MORE",
    )])?;
    for gem in bundle.gems.iter_mut().filter(|g| g.name == "Determination") {
        gem.req_str = 100;
    }
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "Determination") {
        for level in &mut skill.levels {
            level.level_requirement = 10;
        }
    }
    let requirement = |line: &str| -> Res<f64> {
        Ok(eval_in_plate_vest(&bundle, "Determination", line)?.stat("ReqStr"))
    };
    let own = requirement("")?;
    assert!(own > 0.0);
    let line = "Socketed Gems are Supported by Level 1 Tax";
    assert_eq!(requirement(line)?, own * 2.0);
    Ok(())
}

#[test]
fn a_support_can_read_the_removable_fortification() -> TestResult {
    let bundle = with_skills(&[SkillSpec {
        tags: serde_json::json!([{"type": "PerStat", "stat": "RemovableFortification", "div": 5}]),
        ..SkillSpec::support(
            "Consume",
            &["Attack"],
            "consume",
            [50.0, 50.0],
            "Damage",
            "INC",
        )
    }])?;
    let gear = [Gear {
        slot: "Weapon 1",
        text: item("Rusted Sword", &[]),
    }];
    let hit = |config: &[&str]| -> Res<f64> {
        let spec = Spec {
            gear: &gear,
            config,
            groups: &group(&["TestStrike", "Consume"]),
            ..Spec::default()
        };
        Ok(eval_bundle(&spec, &[START_NODE], &bundle)?.stat("MainHand.PhysicalHitAverage"))
    };
    let fortified = r#"<Input name="buffFortification" boolean="true"/>"#;
    assert!(hit(&[fortified])? > hit(&[])? * 2.0);
    Ok(())
}
