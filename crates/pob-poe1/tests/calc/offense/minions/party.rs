//! The buffs of the party members on the minions of the player (`CalcPerform.lua:3095-3195` and
//! `applyAlliedExtraAura`). The boxes are in the format of upstream exports.

use serde_json::json;

use super::fixtures::{SUMMON_GROUP, ZERO_ENEMY_MITIGATION, eval_minion, gem, minion_data};
use crate::calc::fixtures::{START_NODE, SkillSpec, add_skill, assert_close};
use crate::{Spec, TestResult};

fn party(aura: &str, warcry: &str) -> String {
    format!(
        "<Party destination=\"All\" append=\"false\" ShowAdvanceTools=\"false\">\
         <ImportedBuffs name=\"Aura\">{aura}</ImportedBuffs>\
         <ImportedBuffs name=\"Warcry Skills\">{warcry}</ImportedBuffs></Party>"
    )
}

/// `Minion.FireResist` of a build with a minion main skill, the extra skill groups `groups`, the
/// Aura box `aura` and the Warcry box `warcry` of a party member. The minion has no resistance of
/// its own.
fn minion_fire_resist(
    groups: &str,
    aura: &str,
    warcry: &str,
) -> Result<f64, Box<dyn std::error::Error>> {
    let mut bundle = minion_data()?;
    // A warcry without a cooldown has an uptime of 1.
    add_skill(
        &mut bundle,
        &SkillSpec {
            types: &["Warcry"],
            tags: json!([{"type": "GlobalEffect", "effectType": "Warcry"}]),
            ..SkillSpec::spell(
                "TestCry",
                "test_cry_fire_resist",
                [10.0, 10.0],
                "FireResist",
            )
        },
    )?;
    let cry = bundle
        .skills
        .iter_mut()
        .find(|skill| skill.id == "TestCry")
        .ok_or("missing warcry")?;
    "Test Cry".clone_into(&mut cry.name);
    let party = party(aura, warcry);
    let spec = Spec {
        groups: &format!("{SUMMON_GROUP}{groups}"),
        config: &ZERO_ENEMY_MITIGATION,
        party: &party,
        ..Spec::default()
    };
    Ok(eval_minion(&bundle, &spec, &[START_NODE])?.stat("Minion.FireResist"))
}

const PARTY_CRY_150: &str = "Test Cry\n150\n\
    10|Skill:TestCry|FireResist|BASE|-|-|type=GlobalEffect/effectType=Warcry\n---";

#[test]
fn a_stronger_party_warcry_merges_with_the_warcry_of_the_player_on_the_minions() -> TestResult {
    let own_cry = format!(
        "<Skill enabled=\"true\" slot=\"\">{}</Skill>",
        gem("TestCry", "")
    );
    assert_close(minion_fire_resist(&own_cry, "", "")?, 10.0);
    // The warcry of the player sets `AffectedByTest` on the minion, so the party warcry
    // `Test Cry` merges with it, and each modifier keeps the higher value: 10 * 150%.
    assert_close(minion_fire_resist(&own_cry, "", PARTY_CRY_150)?, 15.0);
    let weaker = PARTY_CRY_150.replace("150", "50");
    assert_close(minion_fire_resist(&own_cry, "", &weaker)?, 10.0);
    Ok(())
}

#[test]
fn each_extra_aura_of_the_party_members_reaches_the_minions() -> TestResult {
    // Two appended exports with the same modifier: the minion gets both, without a merge.
    let extra = "extraAura\n\
        7|Tree:1|FireResist|BASE|-|-|-\n\
        7|Tree:1|FireResist|BASE|-|-|-\n---";
    assert_close(minion_fire_resist("", extra, "")?, 14.0);
    Ok(())
}
