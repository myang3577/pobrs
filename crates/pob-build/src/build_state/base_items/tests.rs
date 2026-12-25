//! Tests for base item, unique, rare, viscera, and rune listings.

use serde_json::json;

use super::*;
use crate::GameData;
use crate::tests::game_data;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A base JSON value. Names that start with `Hidden` are hidden bases.
fn base(name: &str, item_type: &str, req_level: u32) -> serde_json::Value {
    let hidden = name.starts_with("Hidden");
    json!({
        "implicit_mod_types": [],
        "name": name, "item_type": item_type, "req_level": req_level, "hidden": hidden,
        "granted_skills_have_no_reservation": false,
        "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0, "sub_type": "Test",
    })
}

#[test]
fn lists_visible_bases_sorted_with_default_slots() -> TestResult {
    let mut game_data = game_data(Game::Poe1)?;
    game_data.data.bases = serde_json::from_value(json!([
        base("Vaal Regalia", "Body Armour", 68),
        base("Steel Ring", "Ring", 1),
        base("Hidden Ring", "Ring", 1),
        base("Plate Vest", "Body Armour", 1),
        base("Coral Ring", "Ring", 1),
        base("Sapphire", "Jewel", 1)
    ]))?;
    let mut state = BuildState::default();
    state.load_game_data(game_data);
    assert_eq!(state.list_base_items(Game::Poe2), []);
    let options = state.list_base_items(Game::Poe1);
    let summary: Vec<_> = options
        .iter()
        .map(|o| (o.name.as_str(), o.default_slot.as_deref()))
        .collect();
    assert_eq!(
        summary,
        [
            ("Plate Vest", Some("Body Armour")),
            ("Vaal Regalia", Some("Body Armour")),
            ("Sapphire", None),
            ("Coral Ring", Some("Ring 1")),
            ("Steel Ring", Some("Ring 1")),
        ]
    );
    Ok(())
}

#[test]
fn a_new_item_has_the_lines_of_its_base() -> TestResult {
    let mut amulet = base("Gold Amulet", "Amulet", 8);
    amulet["implicit"] = json!("(12-20)% increased Rarity\n+5 to Spirit");
    amulet["implicit_mod_types"] = json!([["drop"], []]);
    let mut mace = base("Wooden Club", "One Hand Mace", 1);
    mace["socket_limit"] = json!(2);
    mace["tags"] = json!(["wand"]);
    let mut sword = base("Twilight Longsword", "Two Hand Sword", 1);
    sword["socket_limit"] = json!(1);
    sword["jewel_socket_limit"] = json!(1);
    sword["weapon"] = json!({
        "phys_min": 10.0, "phys_max": 20.0, "fire_min": 0.0, "fire_max": 0.0,
        "cold_min": 0.0, "cold_max": 0.0, "lightning_min": 0.0, "lightning_max": 0.0,
        "chaos_min": 0.0, "chaos_max": 0.0, "crit_chance_base": 5.0,
        "attack_rate_base": 1.4, "range": 16.0, "reload_time_base": null,
    });
    sword["implicit"] = json!("Bejewelled");
    let mut jewel = base("Time-Lost Ruby", "Jewel", 1);
    jewel["sub_type"] = json!("Radius");
    let mut data = serde_json::to_value(&game_data(Game::Poe2)?.data)?;
    data["bases"] = json!([amulet, mace, sword, jewel]);
    let data: GameDataBundle = serde_json::from_value(data)?;
    let lines = |name: &str| {
        data.base_by_name(name)
            .map_or_default(|def| new_item_lines(Game::Poe2, def))
    };
    assert_eq!(
        lines("Gold Amulet"),
        [
            concat!("Implicit", "s: 2"),
            "{tags:drop}(12-20)% increased Rarity",
            "+5 to Spirit"
        ]
    );
    assert_eq!(
        lines("Wooden Club"),
        ["Sockets: S S", concat!("Implicit", "s: 0")]
    );
    assert_eq!(
        lines("Twilight Longsword"),
        [
            "Sockets: S",
            "Sockets: J",
            concat!("Implicit", "s: 1"),
            "Bejewelled",
        ]
    );
    assert_eq!(lines("Time-Lost Ruby")[0], "Radius: Small");
    Ok(())
}

#[test]
fn a_new_item_has_the_quality_of_its_base_and_game() -> TestResult {
    let quality = |game: Game, def: serde_json::Value| -> Result<_, serde_json::Error> {
        Ok(new_item_quality(game, &serde_json::from_value(def)?))
    };
    let mut robe = base("Silk Robe", "Body Armour", 1);
    robe["armour"] = json!({
        "armour_min": 0, "armour_max": 0, "evasion_min": 0, "evasion_max": 0,
        "energy_shield_min": 69, "energy_shield_max": 80, "ward_min": 0, "ward_max": 0,
        "block_chance": 0, "movement_penalty": 3,
    });
    let mut flask = base("Divine Life Flask", "Flask", 1);
    flask["flask"] = json!({
        "buff": [], "charges_max": 45, "charges_used": 15, "duration": 3.5, "life": 2400,
        "mana": 0,
    });
    assert_eq!(quality(Game::Poe1, base("Steel Ring", "Ring", 1))?, None);
    assert_eq!(quality(Game::Poe1, base("Arm", "Viscera", 1))?, Some(0));
    assert_eq!(quality(Game::Poe1, robe)?, Some(20));
    assert_eq!(quality(Game::Poe1, flask)?, Some(20));
    let mut charm = base("Ruby Charm", "Charm", 1);
    charm["quality"] = json!(20);
    let mut jacket = base("Sleek Jacket", "Body Armour", 1);
    jacket["quality"] = json!(20);
    assert_eq!(quality(Game::Poe2, charm)?, Some(0));
    assert_eq!(quality(Game::Poe2, jacket)?, Some(20));
    assert_eq!(quality(Game::Poe2, base("Gold Ring", "Ring", 1))?, None);
    Ok(())
}

#[test]
fn bases_that_share_a_name_get_distinct_labels() -> TestResult {
    let shared = |id: &str, name: &str, level: u32, implicit: Option<&str>| {
        let mut value = base(name, "Ring", level);
        value["base_id"] = json!(id);
        value["implicit"] = json!(implicit);
        value
    };
    let game_data = game_data(Game::Poe2)?;
    let mut data = serde_json::to_value(&game_data.data)?;
    data["bases"] = json!([
        shared(
            "a",
            "Sceptre",
            26,
            Some("Grants Skill: Level (1-20) Purity of Fire")
        ),
        shared(
            "b",
            "Sceptre",
            26,
            Some("Grants Skill: Level (1-20) Purity of Ice")
        ),
        shared("c", "Garb", 45, None),
        shared("d", "Garb", 51, None),
        shared("e", "Mail", 65, None),
        shared("f", "Mail", 65, None),
        shared("g", "Plain", 70, None),
    ]);
    let mut state = BuildState::default();
    state.load_game_data(GameData {
        data: serde_json::from_value(data)?,
        ..game_data
    });
    let options = state.list_base_items(Game::Poe2);
    let summary: Vec<_> = options
        .iter()
        .map(|o| {
            (
                o.label.as_str(),
                o.base_id.as_deref().filter(|_| o.shares_name),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("Sceptre (Purity of Fire)", Some("a")),
            ("Sceptre (Purity of Ice)", Some("b")),
            ("Garb (Level 45)", Some("c")),
            ("Garb (Level 51)", Some("d")),
            ("Mail (#1)", Some("e")),
            ("Mail (#2)", Some("f")),
            ("Plain", None),
        ]
    );
    Ok(())
}

#[test]
fn default_slot_covers_grafts_weapons_and_off_hands() {
    assert_eq!(default_slot("Graft", false), Some("Graft 1"));
    assert_eq!(default_slot("Fishing Rod", true), Some("Weapon 1"));
    assert_eq!(default_slot("Sceptre", true), Some("Weapon 1"));
    assert_eq!(default_slot("Focus", false), Some("Weapon 2"));
    assert_eq!(
        default_slot("Prospero's Coin", false),
        Some("Prospero's Coin 1")
    );
    assert_eq!(default_slot("Ring", false), Some("Ring 1"));
    assert_eq!(default_slot("Jewel", false), None);
}

#[test]
fn lists_uniques_sorted_with_default_slots() -> TestResult {
    let unique = |name: &str, base: &str, item_type: &str| {
        json!({
            "name": name, "base_name": base, "item_type": item_type,
            "raw": format!("Rarity: UNIQUE\n{name}\n{base}"),
            "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
        })
    };
    let mut game_data = game_data(Game::Poe1)?;
    assert_eq!(game_data.data.uniques, [] as [UniqueItemDef; 0]);
    let mut state = BuildState::default();
    state.load_game_data(game_data.clone());
    assert_eq!(state.list_uniques(Game::Poe1), []);
    game_data.data.uniques = serde_json::from_value(json!([
        unique("Taste of Hate", "Sapphire Ring", "Ring"),
        unique("Headhunter", "Leather Belt", "Belt"),
        unique("Brutal Restraint", "Timeless Jewel", "Jewel"),
        unique("Andvarius", "Gold Ring", "Ring"),
    ]))?;
    state.load_game_data(game_data);
    assert_eq!(state.list_uniques(Game::Poe2), []);
    let options = state.list_uniques(Game::Poe1);
    let summary: Vec<String> = options
        .iter()
        .map(|o| format!("{}:{:?}", o.item.name, o.default_slot))
        .collect();
    assert_eq!(
        summary,
        [
            "Andvarius:Some(\"Ring 1\")",
            "Brutal Restraint:None",
            "Headhunter:Some(\"Belt\")",
            "Taste of Hate:Some(\"Ring 1\")",
        ]
    );
    assert_eq!(
        options[2].item.raw,
        "Rarity: UNIQUE\nHeadhunter\nLeather Belt"
    );
    Ok(())
}

#[test]
fn lists_poe2_runes_sorted_and_returns_empty_for_poe1_or_unloaded() -> TestResult {
    let mut state = BuildState::default();
    assert_eq!(state.list_runes(Game::Poe2), []);
    assert_eq!(state.list_runes(Game::Poe1), []);

    let mut poe1 = game_data(Game::Poe1)?;
    poe1.data.runes = serde_json::from_value(json!([
        {"name": "Desert Rune", "base_id": "", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "armour", "kind": "Rune", "lines": ["+12% to Fire Resistance"], "bonded": []}]}
    ]))?;
    state.load_game_data(poe1);
    assert_eq!(state.list_runes(Game::Poe1), []);

    let mut poe2 = game_data(Game::Poe2)?;
    poe2.data.runes = serde_json::from_value(json!([
        {"name": "Iron Rune", "base_id": "", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "weapon", "kind": "Rune", "lines": ["20% increased Physical Damage"], "bonded": []}]},
        {"name": "Desert Rune", "base_id": "", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "armour", "kind": "Rune", "lines": ["+12% to Fire Resistance"], "bonded": ["+1% to Maximum Fire Resistance"]}]}
    ]))?;
    state.load_game_data(poe2);
    let runes = state.list_runes(Game::Poe2);
    assert_eq!(
        runes.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["Desert Rune", "Iron Rune"]
    );
    assert_eq!(runes[0].slots[0].bonded, ["+1% to Maximum Fire Resistance"]);
    Ok(())
}

#[test]
fn lists_poe1_viscera_with_wickerman_slots_and_empty_for_poe2() -> TestResult {
    let mut state = BuildState::default();
    assert_eq!(state.list_viscera(Game::Poe1), []);

    let mut arm = base("Scorched Arm", "Viscera", 1);
    arm["tags"] = json!(["viscera_arm"]);
    let mut head = base("Severed Rhoa Head", "Viscera", 1);
    head["tags"] = json!(["viscera_head"]);
    let mut poe1 = game_data(Game::Poe1)?;
    poe1.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe1",
        "upstream_commit": "test",
        "bases": [arm, head],
        "gems": [],
        "skills": [],
        "viscera": [
            {"name": "Lesser Scorched Arm", "base_name": "Scorched Arm", "item_type": "Viscera", "raw": "Rarity: NORMAL\nScorched Arm"},
            {"name": "Lesser Severed Rhoa Head", "base_name": "Severed Rhoa Head", "item_type": "Viscera", "raw": "Rarity: NORMAL\nSevered Rhoa Head"}
        ]
    })))?;
    state.load_game_data(poe1);

    let items = state.list_viscera(Game::Poe1);
    let summary: Vec<_> = items
        .iter()
        .map(|o| (o.item.name.as_str(), o.default_slot.as_deref()))
        .collect();
    assert_eq!(
        summary,
        [
            ("Lesser Scorched Arm", Some("Arm")),
            ("Lesser Severed Rhoa Head", Some("Head")),
        ]
    );
    assert_eq!(state.list_viscera(Game::Poe2), []);
    Ok(())
}
