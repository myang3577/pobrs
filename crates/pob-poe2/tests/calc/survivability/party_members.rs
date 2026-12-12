//! The Party Member Stats that change the player (`CalcPerform.lua` reads
//! `env.partyMembers.output`). The lines are what upstream exports.

use pob_poe2::calc::CalcOutput;
use serde_json::json;

use crate::common::builders::num;
use crate::common::eval_build;

/// Calculates a character with the Party Member Stats `stats` and the custom modifiers `mods`.
fn eval_party(stats: &str, mods: &[&str]) -> Result<CalcOutput, String> {
    let party = format!(
        r#"<Party destination="All" append="false" ShowAdvanceTools="false"><ImportedBuffs name="PartyMemberStats">{stats}</ImportedBuffs></Party>"#
    );
    let config = format!(
        r#"<Input name="customMods" string="{}"/>"#,
        mods.join("&#10;")
    );
    eval_build(&json!([]), &json!([]), &party, "", &config)
}

#[test]
fn the_fortification_of_a_party_member_makes_the_player_fortified() -> Result<(), String> {
    let mods = ["+10% to Fire Resistance while Fortified"];
    let shared = eval_party(
        "PartyMemberFortifyEqualToYours\nFortificationStacks=20",
        &mods,
    )?;
    let unshared = eval_party("FortificationStacks=20", &mods)?;
    assert_eq!(
        num(&shared, "FireResist")? - num(&unshared, "FireResist")?,
        10.0
    );
    // Upstream gives the player the 20 stacks of the party member.
    assert_eq!(num(&shared, "FortificationStacks")?, 20.0);
    assert!(unshared.number("FortificationStacks").is_none());
    Ok(())
}

#[test]
fn a_party_member_can_share_its_maximum_endurance_charges() -> Result<(), String> {
    let shared = eval_party(
        "PartyMemberMaximumEnduranceChargesEqualToYours\nEnduranceChargesMax=7",
        &[],
    )?;
    assert_eq!(num(&shared, "EnduranceChargesMax")?, 7.0);
    let unshared = eval_party("EnduranceChargesMax=7", &[])?;
    assert_eq!(num(&unshared, "EnduranceChargesMax")?, 3.0);
    Ok(())
}
