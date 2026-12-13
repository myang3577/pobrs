//! A trigger rate clears `skillData.showAverage` after upstream sets the skill flags from it
//! (`CalcOffence.lua:687,3021`): the skill shows its DPS under the average flag.

use serde_json::json;

use super::{near, skill_data, triggered_skills};
use crate::common::builders::{eval_fixture, num, tree_and_constants};

#[test]
fn a_triggered_skill_that_shows_its_average_keeps_the_flag() -> Result<(), String> {
    // Upstream's save of `synthetic/poe2/trigger_hollow_resonance` lists `CombinedAvg` with the
    // value of `TotalDPS`, so the skill has `showAverage` and not `notAverage`.
    let (mut skills, xml) = triggered_skills("HollowResonancePlayer", Some(0.5), 10.0);
    let stats = skills[0]["stat_sets"][0]["constant_stats"]
        .as_array_mut()
        .ok_or("no constant stats")?;
    stats.push(json!({ "key": "show_average", "value": 1.0 }));
    let (tree, constants) = tree_and_constants(&[("show_average", skill_data("showAverage"))])?;
    let none = json!([]);
    let config = r#"<Input name="enemyFireResist" number="0"/>"#;
    let out = eval_fixture(&tree, &constants, (&none, &none, &skills), "", &xml, config)?;
    assert!(out.skill.has_flag("showAverage"));
    assert!(!out.skill.has_flag("notAverage"));
    // 0.1 triggers per second deal 10 damage each.
    near(num(&out, "TotalDPS")?, 1.0)?;
    near(num(&out, "CombinedAvg")?, 1.0)
}
