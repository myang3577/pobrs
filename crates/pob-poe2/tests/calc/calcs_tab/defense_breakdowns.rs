//! Breakdowns of the defenses, the attributes, and the reservations in the Calcs tab.

use pob_core::breakdown::CalcBreakdown;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::armor_base;
use crate::common::calcs_output;

fn custom_mods(lines: &str) -> String {
    format!(r#"<CustomModifierBlock title="T" enabled="true">{lines}</CustomModifierBlock>"#)
}

/// A body armor base with 100 energy shield.
fn robe() -> Value {
    json!([armor_base(
        "Test Robe",
        "Body Armour",
        [0.0, 0.0, 100.0, 0.0]
    )])
}

const ROBE: &str = "<Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nTest Robe</Item>\
    <ItemSet id=\"1\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet></Items>";

fn breakdown<'a>(out: &'a CalcOutput, name: &str) -> Result<&'a CalcBreakdown, String> {
    out.breakdowns
        .as_ref()
        .and_then(|b| b.get(name))
        .ok_or_else(|| format!("no breakdown {name}"))
}

fn rows(out: &CalcOutput, name: &str) -> Result<Vec<Vec<String>>, String> {
    let table = breakdown(out, name)?.tables.first();
    Ok(table.map_or_default(|table| table.rows.clone()))
}

fn row(cells: [&str; 6]) -> Vec<String> {
    cells.map(str::to_owned).to_vec()
}

#[test]
fn defense_slots_list_the_armor_pieces_the_global_base_and_the_conversions() -> Result<(), String> {
    let mods = custom_mods(
        "+20 to maximum Energy Shield\n50% increased maximum Energy Shield\n\
         Convert 50% of maximum Energy Shield to maximum Mana\n5% increased maximum Mana",
    );
    let out = calcs_output(&json!({ "bases": robe() }), ROBE, "", &mods)?;
    let robe = "^xC8C8C8Test Robe";
    assert_eq!(
        rows(&out, "EnergyShield")?,
        [
            row(["100", " x 1.50", "", "150.00", "Body Armour", robe]),
            row(["20", " x 1.50", "", "30.00", "Global", ""]),
        ]
    );
    // The conversion rows show the converted base with the modifiers of the target.
    let conversion = "EnergyShield to Mana conversion";
    assert_eq!(
        rows(&out, "Mana")?,
        [
            row(["50", " x 1.05", "", "52.50", "Body Armour", conversion]),
            row(["10", " x 1.05", "", "10.50", "Global", conversion]),
        ]
    );
    assert_eq!(rows(&out, "Armour")?, Vec::<Vec<String>>::new());
    Ok(())
}

fn damage_shift_types(lines: &str) -> Result<Vec<String>, String> {
    let out = calcs_output(&json!({}), "", "", &custom_mods(lines))?;
    let rows = rows(&out, "PhysicalMaximumHitTaken")?;
    let mut types: Vec<String> = rows
        .into_iter()
        .filter_map(|row| row.into_iter().next())
        .collect();
    types.sort();
    Ok(types)
}

#[test]
fn the_maximum_hit_shows_the_damage_shift_of_upstream() -> Result<(), String> {
    // Upstream's mod cache keeps a third of 5% as 1.6666666666667, so 94.9999...% is left as
    // Physical, which `%d` shows as 94.
    assert_eq!(
        damage_shift_types("5% of Physical Damage from Hits taken as Damage of a Random Element")?,
        [
            "1% as Cold",
            "1% as Fire",
            "1% as Lightning",
            "94% as Physical"
        ]
    );
    // Upstream does not limit the shares to 100% (`CalcDefence.lua:2357-2378`).
    assert_eq!(
        damage_shift_types(
            "60% of Physical Damage from Hits taken as Fire Damage\n\
             60% of Physical Damage from Hits taken as Cold Damage"
        )?,
        ["60% as Cold", "60% as Fire"]
    );
    Ok(())
}

#[test]
fn a_conversion_of_life_reads_the_final_resistances() -> Result<(), String> {
    let resistance = "+100% to Chaos Resistance";
    let base = calcs_output(&json!({}), "", "", &custom_mods(resistance))?;
    let life = base.number("Life").ok_or("no Life")?;
    let chaos = base.number("ChaosResist").ok_or("no ChaosResist")?;
    assert!(chaos > 0.0);

    // The line of Decree of Loyalty.
    let mods = format!(
        "{resistance}\nConvert 1% of maximum Life to twice as much Armour per 1% Chaos Resistance \
         above 0%"
    );
    let out = calcs_output(&json!({}), "", "", &custom_mods(&mods))?;
    assert_eq!(
        out.number("Life"),
        Some((life * (1.0 - chaos / 100.0)).round())
    );
    Ok(())
}

#[test]
fn chaos_inoculation_keeps_scaled_life_for_thresholds_and_breakdowns() -> Result<(), String> {
    let base_mods = "+100 to maximum Life\n50% increased maximum Life";
    let base = calcs_output(&json!({}), "", "", &custom_mods(base_mods))?;
    let life = base.number("Life").ok_or("no Life")?;

    let ci_mods = format!(
        "{base_mods}\nMaximum Life becomes 1, Immune to Chaos Damage\n\
         100% increased Ailment Threshold"
    );
    let out = calcs_output(&json!({}), "", "", &custom_mods(&ci_mods))?;
    assert_eq!(out.number("Life"), Some(1.0));
    assert_eq!(out.number("LifeBeforeChaosInoculation"), Some(life));
    assert_eq!(out.number("StunThreshold"), Some(life));
    assert_eq!(
        out.number("AilmentThreshold"),
        Some((life / 2.0).ceil() * 2.0)
    );
    assert_eq!(
        breakdown(&out, "Life")?.lines.last().map(String::as_str),
        Some("= 1 ^8(Chaos Inoculation)")
    );
    assert_eq!(
        breakdown(&out, "AilmentThreshold")?.lines,
        [
            format!(
                "{} ^8(base from Life before Chaos Inoculation)",
                (life / 2.0).ceil()
            ),
            "x 2.00 ^8(increased/reduced)".to_owned(),
            format!("= {:.2}", (life / 2.0).ceil() * 2.0),
        ]
    );
    assert_eq!(
        breakdown(&out, "StunThreshold")?.lines,
        [format!(
            "{life} ^8(base from Life before Chaos Inoculation)"
        )]
    );
    Ok(())
}
