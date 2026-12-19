//! Messages of a triggered skill when a condition of its trigger does not hold
//! (`infoMessage`, `CalcTriggers.lua:1171,1191,1403`).

use super::sources::{group, linked_spell_bundle, with_sword};
use crate::TestResult;
use crate::calc::fixtures::{SkillSpec, add_skill};

#[test]
fn a_kill_trigger_without_recent_kills_reports_self_cast() -> TestResult {
    let bundle = linked_spell_bundle("Cast on Melee Kill", &["triggeredByMeleeKill"])?;
    let links = ["LinkedSpell", "SupportLinkedTrigger", "TestStrike"];
    let out = with_sword(&bundle, &[group("", &links)])?;
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("Cast on Melee Kill requires recent kills")
    );
    assert_eq!(
        out.skill.info_message2.as_deref(),
        Some("DPS reported assuming Self-Cast")
    );
    Ok(())
}

#[test]
fn call_the_pyre_needs_ignited_enemies() -> TestResult {
    let mut bundle = linked_spell_bundle("Cast on Critical Strike", &[])?;
    let pyre = SkillSpec::spell("CallThePyre", "spell_min_fire", [10.0, 10.0], "FireMin");
    add_skill(&mut bundle, &pyre)?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "CallThePyre") {
        "Call the Pyre".clone_into(&mut skill.name);
    }
    let out = with_sword(&bundle, &[group("", &["CallThePyre", "TestStrike"])])?;
    assert_eq!(
        out.skill.info_message.as_deref(),
        Some("Call the Pyre requires Ignited enemies")
    );
    assert_eq!(out.skill.info_message2, None);
    Ok(())
}
