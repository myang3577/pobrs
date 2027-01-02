//! The price checks of whole items of both games, with the shipped data. Each item text in
//! `fixtures/<game>` has its price check in `fixtures/<game>_checks`.

mod area;
mod beast;
mod crafting_base;
mod directions;
mod gear;
mod item_facts;
mod jewels_and_weapons;
mod known;
mod maps;
mod searched_stats;
mod states_and_facts;
mod unidentified;
mod uniques;
mod viscera;

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_fixtures::{DesktopFixture, shipped_bundle, workspace_data_dir};
use serde_json::{Value, json};

use super::super::matching::StatIndex;
use super::{PriceBound, PriceCheck, facts, properties, totals};
use crate::Sessions;
use crate::assets::AssetStore;
use crate::views::items::clipboard::game_item::GameItem;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/import/trade/price_check/tests/fixtures")
}

fn check(game: Game, name: &str) -> Result<PriceCheck, Box<dyn std::error::Error>> {
    let path = fixtures()
        .join(game.to_string())
        .join(format!("{name}.txt"));
    check_text(game, &fs::read_to_string(path)?)
}

fn check_text(game: Game, text: &str) -> Result<PriceCheck, Box<dyn std::error::Error>> {
    check_with(game, text, PriceCheck::new)
}

/// The result of `check`, a constructor of [`PriceCheck`], for the item `text`.
fn check_with<T>(
    game: Game,
    text: &str,
    check: impl FnOnce(Game, &GameItem, &StatIndex, Option<&GameDataBundle>) -> T,
) -> Result<T, Box<dyn std::error::Error>> {
    let data = shipped_bundle(game)?;
    let trade = TradeData::load_from_dir(game, &workspace_data_dir())?;
    let item = GameItem::read(text, Some(data)).ok_or("not an item")?;
    Ok(check(game, &item, &StatIndex::new(&trade), Some(data)))
}

/// A price check as the popup shows it, and its query.
fn summary(check: &PriceCheck) -> Value {
    let filters: Vec<String> = check
        .filters
        .iter()
        .map(|filter| {
            let mark = if filter.on { "x" } else { " " };
            let mut text = format!("[{mark}] {}", filter.text);
            for (name, value) in [("min", filter.min), ("max", filter.max)] {
                if let Some(value) = value {
                    let _ = write!(text, " | {name} {value}");
                }
            }
            if let Some(slider) = filter.slider {
                let _ = write!(text, " | slider {} to {}", slider.min, slider.max);
            }
            if filter.is_fact {
                text.push_str(" | fact");
            }
            if let Some(icon) = filter.icon {
                let _ = write!(text, " | {icon:?}");
            }
            text
        })
        .collect();
    json!({
        "item": format!("{} ({}), {:?}, {:?}", check.name, check.base_type, check.kind, check.rarity),
        "filters": filters,
        "unknown": check.unknown,
        "query": check.query(),
    })
}

/// The names of the item texts of `game`.
/// The texts of the filters that are on.
fn on(check: &PriceCheck) -> Vec<&str> {
    let on = check.filters.iter().filter(|filter| filter.on);
    on.map(|filter| filter.text.as_str()).collect()
}

fn names(game: Game) -> Result<Vec<String>, std::io::Error> {
    let entries = fs::read_dir(fixtures().join(game.to_string()))?;
    let names = entries.map(|entry| {
        let path = entry?.path();
        Ok(path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    });
    names.collect()
}

fn compare_with_checks(game: Game) -> TestResult {
    let names = names(game)?;
    assert!(names.len() > 10, "{game}");
    for name in names {
        let path = fixtures()
            .join(format!("{game}_checks"))
            .join(format!("{name}.json"));
        let expected: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
        assert_eq!(summary(&check(game, &name)?), expected, "{game} {name}");
    }
    Ok(())
}

#[test]
fn checks_each_type_of_poe1_item() -> TestResult {
    compare_with_checks(Game::Poe1)
}

#[test]
fn checks_each_type_of_poe2_item() -> TestResult {
    compare_with_checks(Game::Poe2)
}

#[test]
fn mods_of_one_stat_add_up_and_costs_have_a_maximum() -> TestResult {
    let ring = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring\n--------\nItem Level: 80\n\
                --------\n+100 to Accuracy Rating\n+20 to Accuracy Rating\n\
                20% increased Attribute Requirements\n10% reduced Attribute Requirements\n\
                -20% to Fire Resistance\nHas a Strange Glow\n--------\nCorrupted";
    let check = check_text(Game::Poe1, ring)?;
    let filters = &summary(&check)["filters"];
    assert_eq!(
        *filters,
        json!([
            "[ ] Total elemental resistance | min -20 | slider -30 to -20",
            "[x] +100 to Accuracy Rating + +20 to Accuracy Rating | min 120 | slider 60 to 120",
            "[x] 20% increased Attribute Requirements + 10% reduced Attribute Requirements | max 10 | slider 10 to 15",
            "[ ] Base: Ruby Ring | fact",
            "[ ] Item level | min 80 | fact",
            "[ ] Corrupted | fact | Currency(\"Vaal Orb\")",
        ])
    );
    assert_eq!(check.unknown, ["Has a Strange Glow"]);
    Ok(())
}

#[test]
fn the_mods_of_a_relic_have_their_own_type() -> TestResult {
    for (game, line, id) in [
        (
            Game::Poe1,
            "8% increased Resolve Aegis",
            "sanctum.stat_1388771661",
        ),
        (
            Game::Poe2,
            "5% increased Honour restored",
            "sanctum.stat_1583320325",
        ),
    ] {
        let relic = format!(
            "Item Class: Small Relics\nRarity: Magic\nUrn Relic\n--------\n\
             Item Level: 80\n--------\n{line}"
        );
        let mut check = check_text(game, &relic)?;
        for filter in &mut check.filters {
            filter.on = filter.text == line;
        }
        assert_eq!(check.query()["stats"][0]["filters"][0]["id"], id, "{game}");
    }
    Ok(())
}

#[test]
fn a_changed_filter_changes_the_next_query() -> TestResult {
    let mut ring = check(Game::Poe1, "rare_ring")?;
    let life = ring.filters.first_mut().ok_or("no filter")?;
    assert_eq!(
        (life.text.as_str(), life.bound),
        ("Total life", PriceBound::Min)
    );
    life.min = Some(80.0);
    for filter in &mut ring.filters[1..] {
        filter.on = filter.text == "Item level";
    }
    let query = ring.query();
    assert_eq!(
        query["stats"],
        json!([{ "type": "and", "filters": [
            { "id": "pseudo.pseudo_total_life", "value": { "min": 80 } },
        ] }])
    );
    assert_eq!(
        query["filters"]["misc_filters"]["filters"]["ilvl"],
        json!({ "min": 85 })
    );
    assert!(ring.filters[1].selected);
    ring.filters[0].min = None;
    assert_eq!(
        ring.query()["stats"][0]["filters"],
        json!([{ "id": "pseudo.pseudo_total_life" }])
    );
    assert!(ring.filters[0].has_effect(), "the item has the stat");
    let level = ring
        .filters
        .iter_mut()
        .find(|filter| filter.on && filter.is_fact);
    let level = level.ok_or("no item level")?;
    level.min = None;
    assert!(!level.has_effect(), "a level needs a value");
    Ok(())
}

#[test]
fn the_search_sorts_by_price_and_opens_in_the_league() -> TestResult {
    let ring = check(Game::Poe2, "rare_ring")?;
    assert_eq!(
        ring.body(),
        json!({ "query": ring.query(), "sort": { "price": "asc" } })
    );
    let page = ring.page_url("Hardcore Test");
    let site = "https://www.pathofexile.com/trade2/search/poe2/Hardcore%20Test/";
    assert!(page.starts_with(site), "{page}");
    Ok(())
}

#[test]
fn a_session_checks_an_item_without_an_open_build() -> TestResult {
    let folder = DesktopFixture::new("price_check")?;
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    sessions
        .assets()
        .set_data_dir(Game::Poe2, &workspace_data_dir());
    let text = fs::read_to_string(fixtures().join("poe2/rare_ring.txt"))?;
    let item = sessions
        .read_game_item(Game::Poe2, &text)
        .ok_or("not an item")?;
    assert!(
        sessions.price_check(Game::Poe2, &item).is_err(),
        "it still loads"
    );
    sessions.load_game_data(&Ok(workspace_data_dir()));
    let found = sessions.price_check(Game::Poe2, &item)?;
    assert_eq!(found, check(Game::Poe2, "rare_ring")?);
    Ok(())
}

#[test]
fn the_shipped_data_has_each_stat_of_the_tables() -> TestResult {
    let mut local = Vec::new();
    for game in [Game::Poe1, Game::Poe2] {
        let trade = TradeData::load_from_dir(game, &workspace_data_dir())?;
        let has_pseudo = |id: &str| trade.pseudo_stats.iter().any(|stat| stat.id == id);
        let index = StatIndex::new(&trade);
        let has_mod = |text: &str| {
            let line = text.replace('#', "1");
            let kinds = ["explicit", "implicit", "rune"].iter();
            kinds
                .map(|kind| index.find(&[kind], &line))
                .any(|found| found.is_some())
        };
        for total in totals::totals(game) {
            assert!(has_pseudo(total.id), "{game} {}", total.id);
            for (part, _) in total.parts {
                assert!(has_mod(part), "{game} {part}");
            }
        }
        if game == Game::Poe1 {
            assert!(facts::INFLUENCES.iter().all(|(_, _, id)| has_pseudo(id)));
        }
        local.push(
            properties::local_mods()
                .filter(|text| has_mod(text))
                .collect::<Vec<_>>(),
        );
    }
    // The games share this table, and a few mods are in one game only.
    for text in properties::local_mods() {
        assert!(local.iter().any(|known| known.contains(&text)), "{text}");
    }
    Ok(())
}

#[test]
fn the_shipped_names_have_the_items_of_the_exchange() -> TestResult {
    for (game, items) in [
        (
            Game::Poe1,
            [
                (
                    "MapFragments/AbyssPinnacleKeyGhastly",
                    "Zorath's Eye of the Endless",
                ),
                (
                    "DivinationCards/DivinationCardHouseOfMirrors",
                    "House of Mirrors",
                ),
                ("Currency/CurrencyModValues", "Divine Orb"),
            ],
        ),
        (
            Game::Poe2,
            [
                (
                    "Currency/OmenOnAbyssAddPrefixes",
                    "Omen of Sinistral Necromancy",
                ),
                ("Expedition/Expedition2Logbook", "Expedition Logbook"),
                ("Gems/ReservationGemUncut10", "Uncut Spirit Gem (Level 10)"),
            ],
        ),
    ] {
        let names = TradeData::load_from_dir(game, &workspace_data_dir())?.currency_names;
        for (id, name) in items {
            let found = names.get(&format!("Metadata/Items/{id}"));
            assert_eq!(found.map(String::as_str), Some(name), "{game} {id}");
        }
    }
    Ok(())
}
