//! Lines that grant an affinity, whose bonuses are game data (`grants (.+ affinity)` upstream).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;
use pob_poe2::item::parse_item_with_data;
use pob_poe2::mod_parser::ModParser;
use serde_json::json;

/// Game data with the Diamond jewel base and two affinities of the exported data.
fn data() -> Result<GameDataBundle, String> {
    let tables = json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [{
            "implicit_mod_types": [], "name": "Diamond", "item_type": "Jewel", "tags": [],
            "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "granted_skills_have_no_reservation": false
        }],
        "affinities": {
            "lesser agility affinity": {"tag": "speed", "lines": [
                "4% increased Skill Speed",
                "2% increased Movement Speed",
                "8% increased Cooldown Recovery Rate"
            ]},
            "moderate marksman affinity": {"tag": "critical", "lines": [
                "15% increased Effect of your Mark Skills",
                "Hits against you have 20% reduced Critical Damage Bonus",
                "15% increased Critical Damage Bonus",
                "+1% to Critical Hit Chance against Marked enemies",
                "Your Marked targets take 7% increased Damage from Critical Hits"
            ]}
        },
        "gems": [], "skills": []
    });
    serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|e| e.to_string())
}

/// `TestItemParse_spec.lua`: "Pale Sovereign's Demand affinities grant their stats".
#[test]
fn pale_sovereigns_demand_affinities_grant_their_stats() -> Result<(), String> {
    let data = data()?;
    let parser = ModParser::new(
        &data,
        &TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    let item = parse_item_with_data(
        "Item Class: Jewels\nRarity: Unique\nPale Sovereign's Demand\nDiamond\n--------\n\
         Limited to: 1\n--------\nItem Level: 82\n--------\n{ Unique Modifier }\n\
         Grants Lesser Agility Affinity(...) — Unscalable Value\n{ Unique Modifier }\n\
         Grants Moderate Marksman Affinity(...) — Unscalable Value\n--------\nCorrupted",
        &data,
        &parser,
    );
    assert_eq!(item.explicit_lines.len(), 2);
    let mut db = ModDB::new();
    for line in &item.explicit_lines {
        let result = parser.parse_item_line_with_source(&line.text(), "Item:Test", &data);
        assert_eq!(result.unparsed_remainder, None, "line: {}", line.line);
        db.add_list(&result.mods);
    }
    let cfg = EvalConfig::default();
    let increased = |db: &ModDB, name: &str| db.sum(ModType::Inc, &[name], &cfg);
    // Each bonus needs one more equipped item with a modifier of the affinity's tag.
    db.state.set_multiplier("AffinityItemspeed", 1.0);
    db.state.set_multiplier("AffinityItemcritical", 2.0);
    assert_eq!(increased(&db, "MovementSpeed"), 0.0);
    assert_eq!(increased(&db, "CritMultiplier"), 0.0);
    db.state.set_multiplier("AffinityItemspeed", 2.0);
    db.state.set_multiplier("AffinityItemcritical", 3.0);
    assert_eq!(increased(&db, "MovementSpeed"), 2.0);
    assert_eq!(increased(&db, "CritMultiplier"), 15.0);
    Ok(())
}

#[test]
fn an_affinity_needs_its_bonuses_from_the_game_data() -> Result<(), String> {
    let data = data()?;
    let parser = ModParser::new(
        &data,
        &TreeNames::default(),
        pob_fixtures::cached_poe2_constants(),
    );
    assert!(
        parser
            .parse_item_line("Grants Lesser Agility Affinity", &data)
            .is_complete()
    );
    assert!(
        !parser
            .parse_item_line("Grants Lesser Unknown Affinity", &data)
            .is_complete()
    );
    assert!(
        !parser
            .parse_mod("Grants Lesser Agility Affinity")
            .is_complete()
    );
    Ok(())
}
