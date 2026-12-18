//! Temporary minion skills: minion skills with the `duration` base flag.

use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build_with_data;
use pob_poe2::calc::CalcOutput;

use super::summoned::minion_data;

const SUMMON: &str = r#"<Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true" skillMinion="Weak"/></Skill>"#;
const MODS: &str = "Temporary Minion Skills have +2 to Limit of Minions summoned\n\
                    +100 to maximum Life if you've used a Minion Skill Recently";

fn summon(base_flags: &[&str]) -> Result<CalcOutput, String> {
    let mut data = minion_data();
    data["skills"][0]["stat_sets"][0]["base_flags"] = json!(base_flags);
    let config = format!(r#"<Input name="customMods" string="{MODS}"/>"#);
    eval_build_with_data(&data, "", SUMMON, &config)
}

#[test]
fn temporary_minion_effects_apply_only_to_minion_skills_with_a_duration() -> Result<(), String> {
    let temporary = summon(&["minion", "duration"])?;
    let persistent = summon(&["minion"])?;
    assert_eq!(
        num(&temporary, "ActiveMinionLimit")? - num(&persistent, "ActiveMinionLimit")?,
        2.0
    );
    assert!(num(&temporary, "Life")? > num(&persistent, "Life")?);
    Ok(())
}
