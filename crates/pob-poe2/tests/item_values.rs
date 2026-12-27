//! Catalysts and modifier magnitudes of item lines, with values from upstream.

#[path = "common/parser.rs"]
mod common_parser;

use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::item::{ModLine, parse_item_with_data};
use pob_poe2::mod_parser::ModParser;
use serde_json::{Value, json};

type TestResult = Result<(), serde_json::Error>;

fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

/// Game data with the exported catalysts and the value formats of the test lines, after `edit`
/// changes its JSON.
fn data_with(edit: impl FnOnce(&mut Value)) -> Result<GameDataBundle, serde_json::Error> {
    let plain = json!([{"scalable": true, "formats": []}]);
    let mut tables = pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "mod_scalability": {
            "# to maximum Life": plain, "#% to Fire Resistance": plain,
            "#% to Cold Resistance": plain, "# to maximum Energy Shield": plain,
            "# Life Regeneration per second":
                [{"scalable": true, "formats": ["per_minute_to_per_second"]}],
        },
    }));
    edit(&mut tables);
    serde_json::from_value(tables)
}

fn resolved_with(text: &str, data: &GameDataBundle) -> Vec<String> {
    let mut item = parse_item_with_data(text, data, parser());
    item.resolve_values(data, parser());
    item.active_lines().into_iter().map(ModLine::text).collect()
}

fn resolved(text: &str) -> Result<Vec<String>, serde_json::Error> {
    Ok(resolved_with(text, &data_with(|_| {})?))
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

/// The game copies the values of a detailed text without the catalyst and the magnitudes.
#[test]
fn a_detailed_copy_scales_with_the_tags_of_its_headers() -> TestResult {
    let lines = resolved(&format!(
        "{RING}--------\nQuality (Life Modifiers): +20% (augmented)\n--------\nItem Level: 80\n\
         --------\n{{ Prefix Modifier \"Hale\" (Tier: 1) — Life }}\n+45(40-49) to maximum Life\n\
         {{ Suffix Modifier \"of Ice\" (Tier: 1) — Cold, Resistance }}\n\
         +35(30-35)% to Cold Resistance\n{{ Suffix Modifier \"of Light\" }}\n\
         30% increased Explicit Life Modifier magnitudes"
    ))?;
    assert_eq!(lines[0], "+67 to maximum Life");
    assert_eq!(lines[1], "+35% to Cold Resistance");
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

/// Carapace scales the lines with the `defences` tag of the client. Every armour, evasion, and
/// energy shield modifier of the game has it.
#[test]
fn carapace_catalyst_scales_the_defence_lines() -> TestResult {
    let text = |tags: &str| {
        format!(
            "{RING}Catalyst: Carapace\nCatalystQuality: 20\nImplicits: 0\n\
             {{tags:{tags}}}+50 to maximum Energy Shield"
        )
    };
    assert_eq!(
        resolved(&text("defences,energy_shield"))?,
        ["+60 to maximum Energy Shield"]
    );
    assert_eq!(
        resolved(&text("energy_shield"))?,
        ["+50 to maximum Energy Shield"]
    );
    Ok(())
}

/// The names, quality lines, and tags of the catalysts come from the game data.
#[test]
fn catalysts_come_from_the_game_data() -> TestResult {
    let named = format!("{RING}Catalyst: Raw Flesh\nCatalystQuality: 20\n{MODS}");
    let quality_line = format!("{RING}Quality (Flesh Modifiers): +20%\n{MODS}");
    let unchanged = [
        "+15% to Fire Resistance",
        "+45 to maximum Life",
        "+35% to Cold Resistance",
    ];
    let data = data_with(|_| {})?;
    assert_eq!(resolved_with(&named, &data), unchanged);
    assert_eq!(resolved_with(&quality_line, &data), unchanged);

    let edited = data_with(|json| {
        for catalyst in json["catalysts"].as_array_mut().into_iter().flatten() {
            if catalyst["id"] == "JewelleryQualityLife" {
                catalyst["name"] = "Raw Flesh".into();
                catalyst["quality_line"] = "Quality (Flesh Modifiers)".into();
                catalyst["tags"] = json!(["resistance"]);
            }
        }
    })?;
    let scaled = [
        "+18% to Fire Resistance",
        "+45 to maximum Life",
        "+42% to Cold Resistance",
    ];
    assert_eq!(resolved_with(&named, &edited), scaled);
    assert_eq!(resolved_with(&quality_line, &edited), scaled);
    Ok(())
}
