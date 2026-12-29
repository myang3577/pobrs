//! The filters for the items that open an area: a contract, a blueprint, a logbook, a Chronicle of
//! Atzoatl, or the key of a trial. Their price depends on the level of the area and on what waits
//! there.

use pob_core::Game;
use serde_json::json;

use super::super::matching::StatIndex;
use super::filter::{FilterKey, FilterTarget, PriceFilter};
use crate::views::items::clipboard::game_item::GameItem;

const HEIST: &str = "heist_filters";
const LOGBOOK: &str = "Expedition Logbook";
const CHRONICLE: &str = "Chronicle of Atzoatl";
const TOME: &str = "Forbidden Tome";

/// The area level of the best tomes. A buyer of a tome with a lower level does not want these.
const HIGHEST_TOME: u32 = 83;

/// The levels from which a logbook or a chronicle gets better.
const LOGBOOK_LEVELS: [u32; 6] = [1, 68, 73, 78, 81, 83];
const CHRONICLE_LEVELS: [u32; 7] = [1, 68, 73, 75, 78, 80, 84];

/// The jobs of a contract, and the keys of the trade site.
const JOBS: [(&str, &str); 9] = [
    ("Lockpicking", "heist_lockpicking"),
    ("Brute Force", "heist_brute_force"),
    ("Perception", "heist_perception"),
    ("Demolition", "heist_demolition"),
    ("Counter-Thaumaturgy", "heist_counter_thaumaturgy"),
    ("Trap Disarmament", "heist_trap_disarmament"),
    ("Agility", "heist_agility"),
    ("Deception", "heist_deception"),
    ("Engineering", "heist_engineering"),
];

/// The rooms of a chronicle that players pay for.
const VALUABLE_ROOMS: [&str; 7] = [
    "Apex of Atzoatl",
    "Apex of Ascension (Tier 3)",
    "Atlas of Worlds (Tier 3)",
    "Cradle of Creation (Tier 3)",
    "Doryani's Institute (Tier 3)",
    "Locus of Corruption (Tier 3)",
    "Wealth of the Vaal (Tier 3)",
];

/// The rooms with the explosives that open an obstructed room.
const EXPLOSIVES_ROOMS: [&str; 3] = [
    "Explosives Room (Tier 1)",
    "Demolition Lab (Tier 2)",
    "Shrine of Unmaking (Tier 3)",
];

/// Whether `item` opens an area. The exchange in the game has the logbooks of `PoE` 2.
pub(super) fn opens_area(game: Game, item: &GameItem) -> bool {
    let is_on_exchange = game == Game::Poe2 && item.base_type == LOGBOOK;
    item.property("Area Level").is_some() && !is_on_exchange
}

/// The filters for the area of `item`.
pub(super) fn area_filters(game: Game, item: &GameItem, index: &StatIndex) -> Vec<PriceFilter> {
    let mut filters: Vec<PriceFilter> = area_level(game, item).into_iter().collect();
    filters.extend(match item.class.as_str() {
        "Contracts" => contract(item),
        "Blueprints" => wings(item),
        _ if item.base_type == LOGBOOK => logbook(item, index),
        _ if item.base_type == CHRONICLE => rooms(item, index),
        _ => Vec::new(),
    });
    filters
}

fn area_level(game: Game, item: &GameItem) -> Option<PriceFilter> {
    let level: u32 = item.property("Area Level")?.parse().ok()?;
    let steps = match item.base_type.as_str() {
        LOGBOOK => &LOGBOOK_LEVELS[..],
        CHRONICLE => &CHRONICLE_LEVELS[..],
        _ => &[],
    };
    let step = steps.iter().rev().find(|step| **step <= level);
    let group = match game {
        Game::Poe1 => "map_filters",
        Game::Poe2 => "misc_filters",
    };
    let lowest = f64::from(*step.unwrap_or(&level));
    let key = FilterKey(group, "area_level");
    let filter = PriceFilter::at_least("Area level", true, lowest, key).fact();
    if item.base_type == TOME && level < HIGHEST_TOME {
        return Some(filter.at_most(lowest));
    }
    Some(filter)
}

fn heist(text: &str, value: u32, key: &'static str) -> PriceFilter {
    PriceFilter::at_least(text, true, f64::from(value), FilterKey(HEIST, key)).fact()
}

/// The job of a contract, and whether its target is priceless.
fn contract(item: &GameItem) -> Vec<PriceFilter> {
    let mut filters: Vec<PriceFilter> = item.text.lines().filter_map(job).collect();
    let target = item.property("Heist Target");
    if target.is_some_and(|target| target.ends_with("(Priceless)")) {
        let key = FilterKey(HEIST, "heist_objective_value");
        let target = FilterTarget::Choice(key, "priceless".into());
        filters.push(PriceFilter::fixed("Priceless target", true, target).fact());
    }
    filters
}

/// The job in a line such as `Requires Lockpicking (Level 5)`, which can end with `(unmet)`.
fn job(line: &str) -> Option<PriceFilter> {
    let (name, level) = line.strip_prefix("Requires ")?.split_once(" (Level ")?;
    let (_, key) = JOBS.iter().find(|(job, _)| *job == name)?;
    let digits = level.split([')', ' ']).next()?;
    Some(heist(name, digits.parse().ok()?, key))
}

/// The wings of a blueprint in a line such as `Wings Revealed: 1/4`.
fn wings(item: &GameItem) -> Vec<PriceFilter> {
    let wings = item.property("Wings Revealed").and_then(|wings| {
        let (revealed, total) = wings.split_once('/')?;
        let total = total.split(' ').next()?;
        Some((revealed.parse().ok()?, total.parse().ok()?))
    });
    wings.map_or_else(Vec::new, |(revealed, total)| {
        vec![
            heist("Wings revealed", revealed, "heist_wings"),
            heist("Total wings", total, "heist_max_wings"),
        ]
    })
}

/// Whether `line` is the name of an area of a logbook or of its faction.
pub(super) fn is_part_of_logbook(line: &str, index: &StatIndex) -> bool {
    let parts = ["Has Logbook Area", "Has Logbook Faction"];
    let mut parts = parts.iter();
    parts.any(|part| index.pseudo(&format!("{part}: {line}")).is_some())
}

/// The factions of the areas of a logbook. A buyer uses one area, so that no faction is on when
/// the logbook has more than one.
fn logbook(item: &GameItem, index: &StatIndex) -> Vec<PriceFilter> {
    let mut filters: Vec<PriceFilter> = Vec::new();
    for line in item.text.lines() {
        if let Some(id) = index.pseudo(&format!("Has Logbook Faction: {line}"))
            && filters.iter().all(|filter| filter.text != line)
        {
            let target = FilterTarget::Stats {
                ids: vec![id.to_owned()],
                invert: false,
            };
            filters.push(PriceFilter::fixed(line, true, target));
        }
    }
    if filters.len() > 1 {
        for filter in &mut filters {
            filter.on = false;
            filter.selected = false;
        }
    }
    filters
}

/// The complete rooms of a chronicle that a player can get to: the open rooms, and with
/// explosives also the obstructed ones.
fn rooms(item: &GameItem, index: &StatIndex) -> Vec<PriceFilter> {
    let below = |title: &'static str| {
        let lines = item.text.lines().skip_while(move |line| *line != title);
        let is_room = |line: &&str| !line.ends_with(" Rooms:") && !line.starts_with('-');
        lines.skip(1).take_while(is_room)
    };
    let has_explosives = below("Open Rooms:").any(|room| EXPLOSIVES_ROOMS.contains(&room));
    let open = below("Open Rooms:").map(|room| (room, true));
    let obstructed = below("Obstructed Rooms:").map(|room| (room, false));
    let filters = open
        .chain(obstructed.filter(|_| has_explosives))
        .filter_map(|(room, is_open)| {
            let is_valuable = VALUABLE_ROOMS.contains(&room);
            if !is_valuable && !room.ends_with("(Tier 3)") {
                return None;
            }
            let id = index.pseudo(&format!("Has Room: {room}"))?.to_owned();
            let target = if is_open {
                // The trade site also has the obstructed rooms, as option 2.
                let value = json!({ "option": 1 });
                FilterTarget::StatValue { id, value }
            } else {
                FilterTarget::Stats {
                    ids: vec![id],
                    invert: false,
                }
            };
            Some(PriceFilter::fixed(room, is_valuable, target))
        });
    filters.collect()
}
