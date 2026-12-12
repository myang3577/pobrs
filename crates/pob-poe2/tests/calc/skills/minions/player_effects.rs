//! What the minion reads of the player: the flasks of the items and the Fortification.

use crate::common::builders::{life_flask, num};
use crate::common::eval_build_with_data;
use pob_poe2::calc::CalcOutput;

use super::summoned::minion_data;

const SUMMON: &str = r#"<Skill mainActiveSkill="1" enabled="true" includeInFullDPS="true"><Gem nameSpec="SummonTest" skillId="SummonTest" level="1" enabled="true"/></Skill>"#;

fn eval(items: &str, mods: &str) -> Result<CalcOutput, String> {
    let mut data = minion_data();
    data["bases"] = serde_json::json!([life_flask()]);
    let config = format!(r#"<Input name="customMods" string="{mods}"/>"#);
    eval_build_with_data(&data, items, SUMMON, &config)
}

/// The minion has the flask values of the player's items (`env.itemModDB`,
/// `CalcOffence.lua:911-915`). Upstream values of the matrix base builds.
#[test]
fn the_minion_has_the_flask_values_of_the_player() -> Result<(), String> {
    let items = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nUltimate Life Flask</Item>\
         <ItemSet id=\"1\"><Slot name=\"Flask 1\" itemId=\"1\"/></ItemSet></Items>";
    let out = eval(items, "")?;
    assert_eq!(num(&out, "Minion.LifeFlaskRecovery")?, 920.0);
    assert_eq!(num(&out, "Minion.LifeFlask1MaxCharges")?, 75.0);
    Ok(())
}

/// A minion has no base maximum Fortification (`CalcSetup.lua:995` is the player's only), so the
/// Fortification of an ally aura gives it 0 stacks and no less damage taken.
#[test]
fn fortification_of_an_ally_aura_gives_a_minion_no_stacks() -> Result<(), String> {
    let out = eval("", "Nearby Allies have +10 Fortification")?;
    assert_eq!(num(&out, "Minion.FortificationStacks")?, 0.0);
    let base = eval("", "")?;
    assert_eq!(
        num(&out, "Minion.FireTakenHitMult")?,
        num(&base, "Minion.FireTakenHitMult")?
    );
    Ok(())
}

/// Allies with Fortification equal to the player's take the player's stacks
/// (`CalcPerform.lua:667`).
#[test]
fn allies_can_have_the_fortification_of_the_player() -> Result<(), String> {
    let mods =
        "You have 5 Fortification&#10;Nearby Allies count as having Fortification equal to yours";
    let out = eval("", mods)?;
    assert_eq!(num(&out, "FortificationStacks")?, 5.0);
    assert_eq!(num(&out, "Minion.FortificationStacks")?, 5.0);
    Ok(())
}
