//! Shared Guard from config and active recovery flasks.

use pob_core::{CalcMode, CalcRequest};
use serde_json::{Value, json};

use crate::common::builders::{life_flask, num};
use crate::common::{calcs_output, calculate_request};

const GUARD: &str = "sharedGuardAbsorb";
const FLASK_MODS: &str = "Life Flasks applied to you grant Guard for 4 seconds equal to 30% of the Life Recovery they apply
Using a Mana Flask grants Guard equal to 50% of Flask's Recovery Amount for 4 seconds";

#[test]
fn configured_guard_caps_at_twice_life_or_energy_shield() -> Result<(), String> {
    let eval = |amount, mods: &str| {
        calcs_output(
            &json!({}),
            "",
            "",
            &format!(
                r#"<Input name="guardAmount" number="{amount}"/>
                <CustomModifierBlock title="Guard" enabled="true">{mods}</CustomModifierBlock>"#
            ),
        )
    };
    let base = eval(0, "")?;
    let partial = eval(20, "")?;
    assert_eq!(base.number(GUARD), None);
    assert_eq!(num(&partial, GUARD)?, 20.0);
    assert_eq!(
        num(&partial, "PhysicalMaximumHitTaken")?,
        num(&base, "PhysicalMaximumHitTaken")? + 20.0
    );
    let life = eval(10_000, "")?;
    assert_eq!(num(&life, GUARD)?, 2.0 * num(&life, "Life")?);
    assert_eq!(life.flag("OnlySharedGuard"), Some(true));
    let shield = eval(
        10_000,
        "+25 to maximum Energy Shield\nMaximum amount of Guard is based on maximum Energy Shield instead",
    )?;
    assert_eq!(num(&shield, GUARD)?, 50.0);
    let lines = shield.breakdowns.as_ref().and_then(|b| b.get(GUARD));
    assert!(lines.is_some(), "missing Guard breakdown");
    Ok(())
}

#[test]
fn guard_config_requires_combat() -> Result<(), String> {
    let input = r#"<Input name="guardAmount" number="20"/>"#;
    let request = CalcRequest {
        mode: CalcMode::Buffed,
        ..CalcRequest::default()
    };
    let result = calculate_request(&json!({}), "", input, &request)?;
    assert_eq!(result.output.number(GUARD), None);
    Ok(())
}

#[test]
fn also_grants_guard_gives_a_full_absorb_rate_up_to_its_amount() -> Result<(), String> {
    let eval = |mods: &str| {
        calcs_output(
            &json!({}),
            "",
            "",
            &format!(
                r#"<CustomModifierBlock title="Charm" enabled="true">{mods}</CustomModifierBlock>"#
            ),
        )
    };
    let out = eval("Also grants 55 Guard")?;
    assert_eq!(num(&out, GUARD)?, 55.0);
    assert_eq!(num(&out, "sharedGuardAbsorbRate")?, 100.0);
    // The larger amount wins, and it stays under twice the maximum Life.
    let larger = eval("Also grants 55 Guard\nAlso grants 107 Guard\n+100 to maximum Life")?;
    assert_eq!(num(&larger, GUARD)?, 107.0);
    let capped = eval("Also grants 10000 Guard")?;
    assert_eq!(num(&capped, GUARD)?, 2.0 * num(&capped, "Life")?);
    Ok(())
}

fn flask_bases() -> Value {
    let mut life = life_flask();
    life["flask"]["life"] = json!(100.0);
    let mut mana = life.clone();
    mana["name"] = json!("Ultimate Mana Flask");
    mana["sub_type"] = json!("Mana");
    mana["flask"]["life"] = json!(0.0);
    mana["flask"]["mana"] = json!(100.0);
    json!({"bases": [life, mana]})
}

#[test]
fn flask_guard_uses_the_largest_source_and_full_recovery() -> Result<(), String> {
    let eval = |life, mana, extra: &str| {
        let items = format!(
            r#"<Items activeItemSet="1">
                <Item id="1">Rarity: NORMAL
Ultimate Life Flask
Quality: 20</Item>
                <Item id="2">Rarity: MAGIC
Ultimate Mana Flask
50% of Recovery applied Instantly
</Item>
                <ItemSet id="1">
                    <Slot name="Flask 1" itemId="1" active="{life}"/>
                    <Slot name="Flask 2" itemId="2" active="{mana}"/>
                </ItemSet>
            </Items>"#
        );
        let config = format!(
            r#"<Input name="guardAmount" number="20"/>
            <CustomModifierBlock title="Flasks" enabled="true">{FLASK_MODS}
{extra}</CustomModifierBlock>"#
        );
        calcs_output(&flask_bases(), &items, "", &config).and_then(|out| num(&out, GUARD))
    };
    assert_eq!(eval(false, false, "")?, 20.0);
    assert_eq!(eval(true, false, "")?, 36.0);
    assert_eq!(eval(false, true, "")?, 50.0);
    assert_eq!(eval(true, true, "")?, 50.0);
    let scaled = eval(
        false,
        true,
        "25% increased Flask Effect Duration\n20% increased Mana Recovery from Flasks",
    )?;
    assert_eq!(scaled, 75.0);
    assert_eq!(
        eval(true, false, "Cannot recover Life other than from Leech")?,
        20.0
    );
    assert_eq!(eval(true, true, "Flasks do not apply to you")?, 20.0);
    Ok(())
}
