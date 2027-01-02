//! The areas. Areas with the same name and the same kind are one entry.

use std::collections::HashMap;

use pob_core::Game;

use super::super::super::ModText;
use super::super::{fact, join_names, lines};
use super::monsters::Monsters;
use super::{add_new, is_unused};
use crate::extract::skills::dat::{Dat, Row};
use crate::reference::{ReferenceEntry, ReferenceFact, ReferenceTable};

pub(super) const MAPS: &str = "Maps";
const LABYRINTH: &str = "The Labyrinth";
const OTHER: &str = "Other Areas";
const EVENTS: &str = "Events and PvP";

/// The kind of the areas whose ID starts with the text. The first one that fits counts.
const KINDS: &[(&str, &str)] = &[
    ("Descent", EVENTS),
    ("EndlessLedge", EVENTS),
    ("MapEndless", EVENTS),
    ("ExileRoyale", EVENTS),
    ("pvp", EVENTS),
    ("ctf", EVENTS),
    ("ffa", EVENTS),
    ("Map", MAPS),
    ("Delve", "Delve"),
    ("Heist", "Heist"),
    ("Expedition", "Expedition"),
    ("Sanctum", "Sanctum"),
    ("Synthesis", "Synthesis"),
    ("Conquerors", "Conquerors"),
    ("Abyss", "Abyss"),
    ("Delirium", "Delirium"),
    ("AtlasExiles", "Atlas Bosses"),
    ("Maven", "Atlas Bosses"),
    ("Uber", "Atlas Bosses"),
];

/// Areas where no player goes.
const INTERNAL: &[&str] = &[
    "NULL",
    "Programming",
    "Design",
    "CharacterSelect",
    "DGRMulti",
    "TGRMulti",
    "PetFlats",
    "BlackTest",
    "CurrentTown",
    "G_login",
    "GallowsLogin",
    "TN_WorldMap",
];

/// The kind of the area `id`. `None` for a hideout and for an area where no player goes.
pub(super) fn kind(game: Game, id: &str) -> Option<String> {
    let is_internal = INTERNAL.iter().any(|name| id.starts_with(name));
    if is_internal || id.contains("Hideout") || id.ends_with("_WorldMap") {
        return None;
    }
    if id.contains("Labyrinth") {
        return Some(LABYRINTH.to_owned());
    }
    if id.contains("SideArea") {
        return Some("Vaal Side Areas".to_owned());
    }
    if let Some(act) = act(game, id) {
        return Some(match (game, act) {
            (Game::Poe1, 11) => "Epilogue".to_owned(),
            _ => format!("Act {act}"),
        });
    }
    let known = KINDS.iter().find(|(start, _)| id.starts_with(start));
    Some(known.map_or(OTHER, |(_, kind)| kind).to_owned())
}

/// The act of an area of the campaign: `2_6_1` is in act 6 of `PoE` 1, `G3_2` in act 3 of `PoE` 2.
pub(super) fn act(game: Game, id: &str) -> Option<u32> {
    let rest = match game {
        Game::Poe1 => id.strip_prefix("1_").or_else(|| id.strip_prefix("2_")),
        Game::Poe2 => id.strip_prefix('G'),
    };
    rest?.split_once('_')?.0.parse().ok()
}

/// The place of an area on the page: the place of its kind and, in an act, its level.
type Place = (usize, u32, i32);

fn place(game: Game, id: &str, kind: &str, level: i32) -> Place {
    let of_kind = KINDS.iter().position(|(_, known)| *known == kind);
    match act(game, id) {
        Some(act) if kind.starts_with("Act") || kind == "Epilogue" => (0, act, level),
        _ if kind == MAPS => (1, 0, 0),
        _ if kind == OTHER => (KINDS.len() + 4, 0, 0),
        _ if kind == EVENTS => (KINDS.len() + 5, 0, 0),
        _ => (of_kind.map_or(2, |place| place + 3), 0, 0),
    }
}

/// The areas of the game, in the order of the campaign and then of the kinds.
pub(super) fn areas(
    game: Game,
    dat: &Dat,
    mods: &ModText,
    monsters: &Monsters,
) -> Result<Vec<ReferenceEntry>, String> {
    let texts = texts(game, dat)?;
    let mut entries: HashMap<(String, String), (Place, ReferenceEntry)> = HashMap::new();
    for area in dat.rows("WorldAreas")? {
        let (id, name) = (area.str("Id")?, area.str("Name")?);
        let Some(kind) = kind(game, &id).filter(|_| !is_unused(&name)) else {
            continue;
        };
        let key = (kind.clone(), name.clone());
        // The Atlas of `PoE` 1 has changed: these areas are the current ones of their name.
        let is_current = id.starts_with("MapWorlds");
        if entries.contains_key(&key) && !is_current {
            continue;
        }
        let mut text = texts.get(&area.index()).cloned().unwrap_or_default();
        text.extend(area_mods(game, mods, area)?);
        // A town comes first in its act.
        let level = if area.flag("IsTown")? {
            0
        } else {
            area.int("AreaLevel")?
        };
        let entry = ReferenceEntry {
            facts: facts(area, has_level(game, &id, &kind, area.int("AreaLevel")?))?,
            tables: monsters.of_area(&kind, &name).into_iter().collect(),
            name,
            text,
            art: None,
            id: id.clone(),
            kind: kind.clone(),
        };
        let _ = entries.insert(key, (place(game, &id, &kind, level), entry));
    }
    let mut entries: Vec<_> = entries.into_values().collect();
    entries.sort_by(|(a_place, a), (b_place, b)| {
        let a_key = (a_place, &a.kind, &a.name);
        a_key.cmp(&(b_place, &b.kind, &b.name))
    });
    Ok(entries.into_iter().map(|(_, entry)| entry).collect())
}

/// The descriptions of the areas of `PoE` 2, by their row. `PoE` 1 has none.
fn texts(game: Game, dat: &Dat) -> Result<HashMap<usize, Vec<Vec<String>>>, String> {
    let mut texts: HashMap<usize, Vec<Vec<String>>> = HashMap::new();
    if game == Game::Poe1 {
        return Ok(texts);
    }
    for area in dat.rows("WorldAreas")? {
        add_text(&mut texts, area, &area.str("Description")?);
    }
    for map in dat.rows("EndGameMaps")? {
        let Some(area) = map.link("Id", "WorldAreas")? else {
            continue;
        };
        for column in ["SpecialMapText", "SpecialMapFlavourText", "FlavourText"] {
            add_text(&mut texts, area, &map.str(column)?);
        }
    }
    Ok(texts)
}

fn add_text(texts: &mut HashMap<usize, Vec<Vec<String>>>, area: Row<'_>, text: &str) {
    let block = lines(text);
    let is_used = block.first().is_some_and(|line| !is_unused(line));
    let texts = texts.entry(area.index()).or_default();
    if is_used && !texts.contains(&block) {
        texts.push(block);
    }
}

/// What is different in the area, such as the experience penalty.
fn area_mods(game: Game, mods: &ModText, area: Row<'_>) -> Result<Option<Vec<String>>, String> {
    let mut all = Vec::new();
    for modifier in area.links("AreaMods", "Mods")? {
        let described = mods.describe(game, modifier.index())?.lines;
        for line in lines(&described.join("\n")) {
            add_new(&mut all, line);
        }
    }
    Ok((!all.is_empty()).then_some(all))
}

/// Whether `level` is the level of the area for each player. Where the level depends on the item
/// that opens the area or on the difficulty, the game has a placeholder.
pub(super) fn has_level(game: Game, id: &str, kind: &str, level: i32) -> bool {
    let placeholders = match game {
        Game::Poe1 => 0..=10,
        Game::Poe2 => 65..=65,
    };
    level > 0 && kind != LABYRINTH && (act(game, id).is_some() || !placeholders.contains(&level))
}

fn facts(area: Row<'_>, has_level: bool) -> Result<Vec<ReferenceFact>, String> {
    let mut facts = Vec::new();
    if has_level {
        let level = area.int("AreaLevel")?;
        facts.push(fact("Area level", &level.to_string()));
    }
    if area.flag("IsTown")? {
        facts.push(fact("Town", "Yes"));
    } else if area.flag("HasWaypoint")? {
        facts.push(fact("Waypoint", "Yes"));
    }
    let mut bosses = Vec::new();
    for boss in area.links("Bosses", "MonsterVarieties")? {
        let name = boss.str("Name")?;
        if !is_unused(&name) {
            add_new(&mut bosses, name);
        }
    }
    let mut connections = Vec::new();
    for other in area.links("Connections", "WorldAreas")? {
        let name = other.str("Name")?;
        if !is_unused(&name) && name != area.str("Name")? {
            add_new(&mut connections, name);
        }
    }
    for (label, names) in [("Bosses", bosses), ("Connected to", connections)] {
        if !names.is_empty() {
            facts.push(fact(label, &join_names(&names)));
        }
    }
    Ok(facts)
}

/// The table of the monsters of an area.
pub(super) fn monster_table(rows: Vec<Vec<String>>) -> ReferenceTable {
    ReferenceTable {
        title: "Monsters".to_owned(),
        columns: ["Monster", "Kind"].map(str::to_owned).to_vec(),
        rows,
    }
}
