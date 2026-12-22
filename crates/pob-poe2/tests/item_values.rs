//! Catalysts and modifier magnitudes of item lines, with values from upstream.

#[path = "common/parser.rs"]
mod common_parser;

use pob_core::mod_scalability::ModScalability;
use pob_poe2::item::{Item, parse_item};
use pob_poe2::mod_parser::ModParser;
use serde_json::json;

type TestResult = Result<(), serde_json::Error>;

fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

fn resolved(text: &str) -> Result<Vec<String>, serde_json::Error> {
    let plain = json!([{"scalable": true, "formats": []}]);
    let table: ModScalability = serde_json::from_value(json!({
        "# to maximum Life": plain, "#% to Fire Resistance": plain, "#% to Cold Resistance": plain,
        "# Life Regeneration per second":
            [{"scalable": true, "formats": ["per_minute_to_per_second"]}],
    }))?;
    let mut item: Item = parse_item(text, parser());
    item.resolve_values(&table, parser());
    Ok(item
        .active_lines()
        .into_iter()
        .map(pob_poe2::item::ModLine::text)
        .collect())
}

const RING: &str = "Rarity: RARE\nDoom Band\nGold Ring\n";
const MODS: &str = "Implicits: 1\n{tags:resistance,fire}+(10-20)% to Fire Resistance\n\
    {tags:life}{range:0.5}+(40-49) to maximum Life\n\
    {tags:cold,resistance}{range:1}+(30-35)% to Cold Resistance";

#[test]
fn a_catalyst_scales_the_lines_with_its_tag() -> TestResult {
    let lines = |catalyst: &str| resolved(&format!("{RING}{catalyst}{MODS}"));
    assert_eq!(
        lines("")?,
        [
            "+15% to Fire Resistance",
            "+45 to maximum Life",
            "+35% to Cold Resistance"
        ]
    );
    assert_eq!(
        lines("Catalyst: Flesh\nCatalystQuality: 20\n")?[1],
        "+54 to maximum Life"
    );
    assert_eq!(
        lines("Catalyst: Tul's\nCatalystQuality: 50\n")?,
        [
            "+15% to Fire Resistance",
            "+45 to maximum Life",
            "+52% to Cold Resistance"
        ]
    );
    Ok(())
}

#[test]
fn the_in_game_quality_line_sets_the_catalyst() -> TestResult {
    let lines = resolved(&format!("{RING}Quality (Fire Modifiers): +20%\n{MODS}"))?;
    assert_eq!(lines[0], "+18% to Fire Resistance");
    assert_eq!(lines[1], "+45 to maximum Life");
    Ok(())
}

#[test]
fn a_catalyst_without_quality_has_twenty_percent() -> TestResult {
    let lines = resolved(&format!("{RING}Catalyst: Xoph's\n{MODS}"))?;
    assert_eq!(lines[0], "+18% to Fire Resistance");
    Ok(())
}

#[test]
fn an_unscalable_line_ignores_the_catalyst() -> TestResult {
    let lines = resolved(&format!(
        "{RING}Catalyst: Flesh\nImplicits: 0\n{{tags:life}}+10 to maximum Life - Unscalable Value"
    ))?;
    assert_eq!(lines, ["+10 to maximum Life"]);
    Ok(())
}

#[test]
fn a_magnitude_line_scales_the_other_lines() -> TestResult {
    let lines = resolved(&format!(
        "{RING}Catalyst: Flesh\nCatalystQuality: 20\n{MODS}\n\
         30% increased Explicit Life Modifier magnitudes"
    ))?;
    // 45 * (1 + 0.2 + 0.3), rounded down.
    assert_eq!(lines[1], "+67 to maximum Life");
    assert_eq!(lines[2], "+35% to Cold Resistance");
    Ok(())
}

#[test]
fn a_rolled_regeneration_keeps_its_decimal() -> TestResult {
    let lines = resolved(&format!(
        "{RING}Implicits: 0\n{{range:0.5}}(4-5) Life Regeneration per second"
    ))?;
    assert_eq!(lines, ["4.5 Life Regeneration per second"]);
    Ok(())
}

#[test]
fn carapace_catalyst_scales_energy_shield_tag() -> TestResult {
    let table: ModScalability = serde_json::from_value(json!({
        "# to maximum Energy Shield": [{"scalable": true, "formats": []}],
    }))?;
    let mut item = parse_item(
        &format!(
            "{RING}Catalyst: Carapace\nCatalystQuality: 20\nImplicits: 0\n\
             {{tags:energy_shield}}+50 to maximum Energy Shield"
        ),
        parser(),
    );
    item.resolve_values(&table, parser());
    assert_eq!(
        item.active_lines()[0].text(),
        "+60 to maximum Energy Shield"
    );
    Ok(())
}
