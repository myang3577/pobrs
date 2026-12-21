use std::collections::HashMap;

use pob_core::Game;
use pob_data_gen::game_data::WeaponTypeDef;
use serde_json::json;

use super::database::{
    CatalogItem, CharacterLimits, DatabaseFilters, DatabaseKind, NO_LEAGUE, RequirementFilter,
    SearchMode, SourceFilter, catalog_item_matches_slot, database_row_name, filter_items,
    league_options, slot_filters_for_game, sort_by_change, sources_for_game, type_options,
};
use super::pool::resolve_ctrl_click_slot;
use crate::tests::{test_data_internal, test_state};

fn unique(name: &str, base: &str, item_type: &str) -> CatalogItem {
    CatalogItem {
        name: name.to_owned(),
        base_name: base.to_owned(),
        base_id: None,
        item_type: item_type.to_owned(),
        raw: format!("Rarity: UNIQUE\n{name}\n{base}\n+10 to {name} Power"),
        league: None,
        source: None,
        req_level: 0,
        req_str: 0,
        req_dex: 0,
        req_int: 0,
        base_lines: Vec::new(),
        default_slot: None,
        weapon_type: None,
    }
}

/// A unique item of a weapon type that takes one hand or two, `(one_hand, melee)`.
fn weapon(name: &str, base: &str, item_type: &str, (one_hand, melee): (bool, bool)) -> CatalogItem {
    let weapon_type = WeaponTypeDef {
        flag: String::new(),
        one_hand,
        melee,
        label: None,
    };
    CatalogItem {
        default_slot: Some("Weapon 1".to_owned()),
        weapon_type: Some(weapon_type),
        ..unique(name, base, item_type)
    }
}

fn names<'a>(rows: &[&'a CatalogItem]) -> Vec<&'a str> {
    rows.iter().map(|item| item.name.as_str()).collect()
}

fn catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            league: Some("Legion, Sentinel".to_owned()),
            req_level: 60,
            req_str: 100,
            ..unique("Headhunter", "Leather Belt", "Belt")
        },
        CatalogItem {
            source: Some("No longer obtainable".to_owned()),
            ..unique("Old Ring", "Gold Ring", "Ring")
        },
        CatalogItem {
            source: Some("Drops from unique{Shaper}".to_owned()),
            ..weapon(
                "Starforge",
                "Infernal Sword",
                "Two Handed Sword",
                (false, true),
            )
        },
        CatalogItem {
            league: Some("Race Events".to_owned()),
            ..unique("Racer", "Iron Ring", "Ring")
        },
        unique("The Pariah", "Unset Ring", "Ring"),
    ]
}

fn filtered(filters: &DatabaseFilters, limits: &CharacterLimits) -> Vec<String> {
    let items = catalog();
    names(&filter_items(&items, filters, limits, Game::Poe1))
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[test]
fn filters_by_source_obtainable_first() {
    let limits = CharacterLimits::default();
    let defaults = DatabaseFilters::default();
    assert_eq!(
        filtered(&defaults, &limits),
        ["Headhunter", "Starforge", "The Pariah"]
    );
    let unobtainable = DatabaseFilters {
        source: SourceFilter::Unobtainable,
        ..DatabaseFilters::default()
    };
    assert_eq!(filtered(&unobtainable, &limits), ["Old Ring", "Racer"]);
    let boss = DatabaseFilters {
        source: SourceFilter::Boss,
        ..DatabaseFilters::default()
    };
    assert_eq!(filtered(&boss, &limits), ["Starforge"]);
    let core = DatabaseFilters {
        source: SourceFilter::Core,
        ..DatabaseFilters::default()
    };
    assert_eq!(
        filtered(&core, &limits),
        ["Headhunter", "Racer", "The Pariah"]
    );
}

/// The items of any source that `filters` keep for a level 70 character with 50 strength.
fn any(filters: DatabaseFilters) -> Vec<String> {
    let limits = CharacterLimits {
        level: 70.0,
        strength: 50.0,
        dexterity: 0.0,
        intelligence: 0.0,
    };
    filtered(
        &DatabaseFilters {
            source: SourceFilter::Any,
            ..filters
        },
        &limits,
    )
}

#[test]
fn filters_by_slot_type_league_and_requirement() {
    assert_eq!(
        any(DatabaseFilters {
            slot: "Ring".to_owned(),
            ..DatabaseFilters::default()
        }),
        ["Old Ring", "Racer", "The Pariah"]
    );
    assert_eq!(
        any(DatabaseFilters {
            item_type: "Jewellery".to_owned(),
            ..DatabaseFilters::default()
        })
        .len(),
        4
    );
    assert_eq!(
        any(DatabaseFilters {
            item_type: "Two Handed Melee".to_owned(),
            ..DatabaseFilters::default()
        }),
        ["Starforge"]
    );
    assert_eq!(
        any(DatabaseFilters {
            league: "Sentinel".to_owned(),
            ..DatabaseFilters::default()
        }),
        ["Headhunter"]
    );
    assert_eq!(
        any(DatabaseFilters {
            league: NO_LEAGUE.to_owned(),
            ..DatabaseFilters::default()
        }),
        ["Old Ring", "Starforge", "The Pariah"]
    );
    assert_eq!(
        any(DatabaseFilters {
            requirement: RequirementFilter::Level,
            ..DatabaseFilters::default()
        })
        .len(),
        5
    );
    assert_eq!(
        any(DatabaseFilters {
            requirement: RequirementFilter::Useable,
            ..DatabaseFilters::default()
        })
        .len(),
        4
    );
}

#[test]
fn filters_by_query_in_each_search_mode() {
    assert_eq!(
        any(DatabaseFilters {
            query: "pariah | starforge".to_owned(),
            ..DatabaseFilters::default()
        }),
        ["Starforge", "The Pariah"]
    );
    assert_eq!(
        any(DatabaseFilters {
            query: "(pariah|racer|starforge) -the".to_owned(),
            search_mode: SearchMode::Names,
            ..DatabaseFilters::default()
        }),
        ["Starforge", "Racer"]
    );
    assert_eq!(
        any(DatabaseFilters {
            query: "unset".to_owned(),
            search_mode: SearchMode::Names,
            ..DatabaseFilters::default()
        }),
        ["The Pariah"]
    );
    assert_eq!(
        any(DatabaseFilters {
            query: "unset".to_owned(),
            search_mode: SearchMode::Modifiers,
            ..DatabaseFilters::default()
        }),
        Vec::<String>::new()
    );
    assert_eq!(
        any(DatabaseFilters {
            query: "racer power".to_owned(),
            search_mode: SearchMode::Modifiers,
            ..DatabaseFilters::default()
        }),
        ["Racer"]
    );
}

#[test]
fn matches_anchored_regexes_against_individual_lines_in_both_modes() {
    let items = vec![
        CatalogItem {
            raw:
                "Rarity: UNIQUE\nEmber Band\nRuby Ring\n+10 to Strength\n25% increased Fire Damage"
                    .to_owned(),
            ..unique("Ember Band", "Ruby Ring", "Ring")
        },
        CatalogItem {
            raw: "Rarity: UNIQUE\nPlain Band\nIron Ring\n+10 to Dexterity\n+20 to maximum Life"
                .to_owned(),
            ..unique("Plain Band", "Iron Ring", "Ring")
        },
    ];
    let limits = CharacterLimits::default();
    let run = |query: &str, search_mode: SearchMode| {
        let filters = DatabaseFilters {
            query: query.to_owned(),
            search_mode,
            source: SourceFilter::Any,
            ..DatabaseFilters::default()
        };
        names(&filter_items(&items, &filters, &limits, Game::Poe1))
    };

    for mode in [SearchMode::Anywhere, SearchMode::Modifiers] {
        assert_eq!(run(r"/^\d+% increased/", mode), ["Ember Band"]);
        assert_eq!(run(r"/^\+10 to/", mode), ["Ember Band", "Plain Band"]);
        assert_eq!(run(r"/^\+20 to maximum Life$/", mode), ["Plain Band"]);
    }
    assert_eq!(
        run("/^Rarity:/", SearchMode::Anywhere),
        ["Ember Band", "Plain Band"]
    );
    assert_eq!(run("/^Rarity:/", SearchMode::Modifiers), Vec::<&str>::new());
}

#[test]
fn lists_type_groups_leagues_and_game_choices() {
    let items = catalog();
    assert_eq!(
        type_options(&items),
        [
            "Armour",
            "Jewellery",
            "One Handed Melee",
            "Two Handed Melee",
            "Belt",
            "Ring",
            "Two Handed Sword"
        ]
    );
    assert_eq!(
        league_options(&items),
        [NO_LEAGUE, "Legion", "Race Events", "Sentinel"]
    );
    assert_eq!(sources_for_game(Game::Poe1).len(), 8);
    assert!(!sources_for_game(Game::Poe2).contains(&SourceFilter::Core));
    assert_eq!(slot_filters_for_game(Game::Poe2).len(), 10);
    assert_eq!(
        DatabaseKind::for_game(Game::Poe2),
        [DatabaseKind::Unique, DatabaseKind::Rare]
    );
    assert_eq!(DatabaseKind::Rare.label(), "Rare Templates");
    assert_eq!(RequirementFilter::Useable.label(), "Current useable");
    assert_eq!(SourceFilter::Core.label(), "Core Drop Pool");
}

#[test]
fn matches_catalog_items_to_slots() {
    let sword = weapon("A", "B", "One Handed Sword", (true, true));
    let bow = weapon("A", "B", "Bow", (false, false));
    let spear = weapon("A", "B", "Spear", (true, true));
    assert!(catalog_item_matches_slot(
        Game::Poe1,
        "Weapon 1 Swap",
        &sword
    ));
    assert!(catalog_item_matches_slot(Game::Poe1, "Weapon 2", &sword));
    assert!(!catalog_item_matches_slot(Game::Poe1, "Weapon 2", &bow));
    assert!(!catalog_item_matches_slot(Game::Poe2, "Weapon 2", &spear));
    assert!(catalog_item_matches_slot(
        Game::Poe2,
        "Ring 3",
        &unique("A", "B", "Ring")
    ));
    let life = unique("A", "Ultimate Life Flask", "Flask");
    assert!(catalog_item_matches_slot(Game::Poe2, "Flask 1", &life));
    assert!(!catalog_item_matches_slot(Game::Poe2, "Flask 2", &life));
    let head = CatalogItem {
        default_slot: Some("Head".to_owned()),
        ..unique("A", "B", "Viscera")
    };
    assert!(catalog_item_matches_slot(Game::Poe1, "Head", &head));
    assert!(!catalog_item_matches_slot(Game::Poe1, "Arm", &head));
    assert!(catalog_item_matches_slot(Game::Poe1, "", &head));
}

#[test]
fn names_rows_and_sorts_them_by_change() {
    let boots = unique(
        "Two-Toned Shoes",
        "Two-Toned Boots (Armour/Evasion)",
        "Boots",
    );
    assert_eq!(
        database_row_name(&boots),
        "Two-Toned Shoes, Two-Toned Boots"
    );
    let template = CatalogItem {
        raw: "Rarity: MAGIC\nArmour Helmet".to_owned(),
        ..unique("Armour Helmet", "Iron Hat", "Helmet")
    };
    assert_eq!(database_row_name(&template), "Armour Helmet");

    let items = catalog();
    let mut rows: Vec<&CatalogItem> = items.iter().collect();
    let changes = HashMap::from([
        (items[1].raw.clone(), Some(5.0)),
        (items[2].raw.clone(), Some(10.0)),
        (items[0].raw.clone(), None),
    ]);
    sort_by_change(&mut rows, &changes);
    assert_eq!(
        names(&rows),
        ["Starforge", "Old Ring", "Headhunter", "The Pariah", "Racer"]
    );
}

#[test]
fn ctrl_click_equips_a_poe2_sceptre_in_the_main_hand() -> Result<(), Box<dyn std::error::Error>> {
    // A `PoE` 2 sceptre has no weapon type, but its `onehand` tag lets the main hand take it.
    let state = test_state();
    let mut game_data = test_data_internal(Game::Poe2)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [{
            "name": "Rattling Sceptre", "item_type": "Sceptre", "tags": ["onehand", "sceptre"],
            "implicit_mod_types": [], "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false,
        }],
        "uniques": [{
            "name": "Font of Power", "base_name": "Rattling Sceptre", "item_type": "Sceptre",
            "raw": "Rarity: UNIQUE\nFont of Power\nRattling Sceptre", "league": null,
            "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
        }],
    })))?;
    state.lock()?.load_game_data(game_data);
    let [option] = <[_; 1]>::try_from(state.list_uniques(Game::Poe2)?)
        .map_err(|options| format!("expected one unique, got {}", options.len()))?;
    let sceptre = CatalogItem::from(option);
    let slots = ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"];
    let target = |weapon_set, shift| {
        resolve_ctrl_click_slot(sceptre.default_slot.as_deref(), weapon_set, shift, |slot| {
            slots.contains(&slot) && catalog_item_matches_slot(Game::Poe2, slot, &sceptre)
        })
    };
    assert_eq!(target(1, false).as_deref(), Some("Weapon 1"));
    assert_eq!(target(1, true).as_deref(), Some("Weapon 2"));
    assert_eq!(target(2, false).as_deref(), Some("Weapon 1 Swap"));
    Ok(())
}
