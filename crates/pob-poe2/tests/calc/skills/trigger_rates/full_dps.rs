//! The trigger name of a triggered skill in Full DPS (`Calcs.lua:372,390`), which the saved file
//! writes as the `source` of a `FullDPSSkill` (`Build.lua:1211`).

use pob_poe2::calc::CalcOutput;

use super::{DODGE_SUPPORT, eval_meta, eval_triggered};

fn triggers(out: &CalcOutput) -> Vec<(&str, Option<&str>)> {
    out.full_dps_parts
        .iter()
        .filter(|part| !part.name.starts_with("Full ") && !part.name.starts_with("Best "))
        .map(|part| (part.name.as_str(), part.trigger.as_deref()))
        .collect()
}

#[test]
fn a_skill_in_a_meta_gem_has_the_meta_gem_as_its_trigger() -> Result<(), String> {
    // `metaGemTriggerHandler` sets `infoTrigger` to the name of the meta gem
    // (`CalcTriggers.lua:568`).
    let out = eval_meta(DODGE_SUPPORT, &["First"], "")?;
    assert_eq!(triggers(&out), [("First", Some("Meta"))]);
    Ok(())
}

#[test]
fn a_skill_that_triggers_itself_has_its_own_name_as_its_trigger() -> Result<(), String> {
    // `defaultTriggerHandler` sets `infoTrigger` to the name of the triggered skill
    // (`CalcTriggers.lua:729,934`).
    let id = "HollowResonancePlayer";
    let out = eval_triggered(id, Some(0.5), 10.0)?;
    assert_eq!(triggers(&out), [(id, Some(id))]);
    Ok(())
}

#[test]
fn a_skill_that_assumes_self_cast_has_no_trigger() -> Result<(), String> {
    // `assumeSelfCast` sets an empty `infoTrigger` (`CalcTriggers.lua:435`).
    let out = eval_meta("SupportMetaCastOnMinionDeathPlayer", &["First"], "")?;
    assert_eq!(triggers(&out), [("First", None)]);
    Ok(())
}
