//! Breakdowns of the defences, the attributes, and the reservations in the Calcs tab.

use pob_core::breakdown::CalcBreakdown;
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

use crate::common::builders::armour_base;
use crate::common::calcs_output;

fn custom_mods(lines: &str) -> String {
    format!(r#"<CustomModifierBlock title="T" enabled="true">{lines}</CustomModifierBlock>"#)
}

/// A body armour base with 100 energy shield.
fn robe() -> Value {
    json!([armour_base(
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
fn defence_slots_list_the_armour_pieces_the_global_base_and_the_conversions() -> Result<(), String>
{
    let mods = custom_mods(
        "+20 to maximum Energy Shield\n50% increased maximum Energy Shield\n\
         Convert 50% of maximum Energy Shield to maximum Mana",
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
    // The conversion rows show the converted base with the modifiers of the target: a quest
    // reward gives 5% increased mana.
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
