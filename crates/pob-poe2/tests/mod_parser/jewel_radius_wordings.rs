//! Jewel lines that name a size of the exported jewel radii.

use pob_core::Game;
use pob_core::mod_db::{Mod, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;
use pob_poe2::mod_parser::ModParser;

use crate::parse_ok;

/// The `JewelData` key and value of `mods`.
fn jewel_data(mods: &[Mod]) -> Option<(String, f64)> {
    let [jewel] = mods else { return None };
    let ModValue::ListEntry(entry) = &jewel.value else {
        return None;
    };
    let key = match entry.get("key")? {
        ModValue::Text(key) => key.clone(),
        _ => return None,
    };
    Some((key, entry.get("value")?.as_number()?))
}

#[test]
fn ring_and_upgrade_lines_take_the_index_of_their_radius() {
    for (line, key, index) in [
        (
            "Only affects Passives in Very Small Ring",
            "radiusIndex",
            5.0,
        ),
        (
            "Only affects Passives in Medium-Small Ring",
            "radiusIndex",
            7.0,
        ),
        ("Affects Passives in Massive Ring", "radiusIndex", 12.0),
        (
            "Upgrades Radius to Very Large",
            "timeLostJewelRadiusOverride",
            4.0,
        ),
    ] {
        assert_eq!(
            jewel_data(&parse_ok(line)),
            Some((key.to_owned(), index)),
            "{line}"
        );
    }
}

#[test]
fn radius_lines_come_from_the_game_data() -> Result<(), serde_json::Error> {
    let tables = serde_json::json!({"game": Game::Poe2, "upstream_commit": "t"});
    let mut data: GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    data.jewel_radii.swap(4, 5);
    let parser = ModParser::new(
        &data,
        &TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    let small = parser.parse_mod("Only affects Passives in Small Ring").mods;
    assert_eq!(jewel_data(&small), Some(("radiusIndex".to_owned(), 5.0)));
    Ok(())
}
