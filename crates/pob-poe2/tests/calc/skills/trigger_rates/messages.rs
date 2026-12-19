//! Messages of a triggered main skill (`infoMessage` and `infoMessage2`, `CalcTriggers.lua`).

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use super::{
    CRIT_SUPPORT, DODGE_SUPPORT, eval_alone, eval_meta, eval_meta_with, eval_triggered, mods, near,
    spell, with_level,
};
use crate::common::builders::num;
use crate::common::skill_def;

const SELF_CAST: &str = "DPS reported assuming Self-Cast";

fn messages(out: &CalcOutput) -> (Option<&str>, Option<&str>) {
    (
        out.skill.info_message.as_deref(),
        out.skill.info_message2.as_deref(),
    )
}

#[test]
fn a_meta_gem_names_the_skill_that_gives_its_energy() -> Result<(), String> {
    // Dodge rolls are no skill (`CalcTriggers.lua:560-562`).
    let dodge = eval_meta(DODGE_SUPPORT, &["First"], "")?;
    assert_eq!(messages(&dodge), (Some("Meta Trigger"), None));
    let source = with_level(spell("Source"), "crit_chance", 10.0);
    let first = spell("First");
    let crit = eval_meta_with(CRIT_SUPPORT, &["First"], "", &first, &source, false)?;
    assert_eq!(messages(&crit), (Some("Meta's Trigger: Source"), None));
    // A source without Critical Hits gives no Energy, but still triggers (`CalcTriggers.lua:480`).
    let no_crit = eval_meta(CRIT_SUPPORT, &["First"], "")?;
    assert_eq!(messages(&no_crit), (Some("Meta's Trigger: Source"), None));
    Ok(())
}

#[test]
fn a_meta_gem_without_energy_assumes_self_cast() -> Result<(), String> {
    let warcry = skill_def("Source", Some(1.0), &["Warcry"], &["warcry"], &json!([]));
    let first = spell("First");
    let out = eval_meta_with(CRIT_SUPPORT, &["First"], "", &first, &warcry, false)?;
    assert_eq!(
        messages(&out),
        (Some("No Meta Triggering Skill Found"), Some(SELF_CAST))
    );
    // The build uses no Charm charges.
    let out = eval_meta("SupportMetaCastOnCharmUsePlayer", &["First"], "")?;
    assert_eq!(
        messages(&out),
        (
            Some("Meta gains no Energy from Charm Charges"),
            Some(SELF_CAST)
        )
    );
    Ok(())
}

#[test]
fn a_meta_gem_without_a_config_assumes_self_cast() -> Result<(), String> {
    // `CalcTriggers.lua:1036-1038`. The trigger rate stays that of a self-cast skill.
    let unsupported = "SupportSpellslingerPlayer";
    let out = eval_meta(unsupported, &["First"], "")?;
    assert_eq!(
        messages(&out),
        (Some("Meta is not supported yet"), Some(SELF_CAST))
    );
    assert!(out.number("SkillTriggerRate").is_none());
    let alone = eval_alone(&spell("First"), "")?;
    near(num(&out, "TotalDPS")?, num(&alone, "TotalDPS")?)
}

#[test]
fn a_triggered_skill_names_its_source() -> Result<(), String> {
    let out = eval_triggered("HollowResonancePlayer", Some(0.5), 10.0)?;
    assert_eq!(
        messages(&out),
        (Some("HollowResonancePlayer's Trigger: Source"), None)
    );

    let mut triggered = skill_def(
        "ElementalExpressionTriggeredPlayer",
        Some(0.0),
        &["Spell", "Damage"],
        &["spell", "hit"],
        &json!([]),
    );
    triggered["name"] = json!("Elemental Expression");
    let line = mods("Trigger Elemental Expression on Melee Critical Hit");
    let out = eval_alone(&with_level(triggered, "cooldown", 0.2), &line)?;
    assert_eq!(
        messages(&out),
        (
            Some("No Elemental Expression Triggering Skill Found"),
            Some(SELF_CAST)
        )
    );
    Ok(())
}
