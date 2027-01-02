//! The monsters. Monsters with the same name are one entry, with a table of their versions.

use std::collections::{BTreeMap, HashMap, HashSet};

use pob_core::Game;

use super::super::{fact, join_names};
use super::areas::{MAPS, kind as area_kind, monster_table};
use super::{add_new, is_unused};
use crate::extract::monsters::SpawnIndex;
use crate::extract::skills::dat::{Dat, Row};
use crate::reference::{ReferenceEntry, ReferenceFact, ReferenceTable};

const ELEMENTS: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];
/// The tag of a thing that only acts for a monster or an area.
const HELPER_TAG: &str = "is_daemon";
/// The kind of a boss without a type.
const OTHER: &str = "Other";
/// The names of copies of a player, and of things and tests that no player sees.
const HELPERS: [&str; 24] = [
    "Blood Trail Daemon",
    "ChaosEssenceVine",
    "Chest",
    "Clone",
    "Daemon",
    "Disabled Spectre",
    "Double",
    "Invisible",
    "Invisible Fire",
    "LeapLeapLeap",
    "N/A",
    "RENAME ME",
    "ROCK OUT",
    "TEST",
    "TESTORATOR",
    "THIS IS A BUG",
    "Test Trap",
    "Testling",
    "Totem",
    "Turret",
    "Wall",
    "WhirlingBlade",
    "placeholder boss",
    "Wasp",
];
/// The folders of test monsters, and of things that only carry an effect.
const HELPER_FOLDERS: [&str; 4] = ["/Dummy/", "/Avatar/", "/InvisibleFire/", "/InvisibleAura/"];
/// The names of the skills that say nothing.
const PLAIN_SKILLS: [&str; 11] = [
    "Default Attack",
    "Basic Attack",
    "Face Last Target",
    "Table Charge",
    "???",
    "FigureHead Incinerate",
    "Inca Boss Freezing Pulse",
    "Izaro Warp",
    "Kill",
    "Talisman Degen",
    "WIP",
];

/// The labels of the stats of a monster.
const STATS: [&str; 4] = ["Life", "Damage", "Attack time", "Resistances"];

/// The monsters of a game, by name.
pub(super) struct Monsters {
    monsters: BTreeMap<String, Monster>,
}

/// The monsters with one name.
#[derive(Default)]
struct Monster {
    id: String,
    kind: String,
    versions: Vec<[String; STATS.len()]>,
    skills: Vec<String>,
    /// The areas with the monster as a boss.
    boss_of: Vec<Place>,
    /// The areas with a pack of the monster.
    found_in: Vec<Place>,
}

/// The name and the kind of an area.
type Place = (String, String);

impl Monsters {
    pub(super) fn load(game: Game, dat: &Dat, spawns: &SpawnIndex) -> Result<Self, String> {
        let places = places(game, dat)?;
        let boss_areas = boss_areas(dat, &places)?;
        // Another row of a boss, such as the one of a later phase, can have no area.
        let varieties = dat.rows("MonsterVarieties")?.into_iter();
        let bosses = varieties.filter(|row| boss_areas.contains_key(&row.index()));
        let bosses = bosses
            .map(|row| row.str("Name"))
            .collect::<Result<HashSet<_>, _>>()?;
        let mut monsters: BTreeMap<String, Monster> = BTreeMap::new();
        for row in dat.rows("MonsterVarieties")? {
            let full_name = row.str("Name")?;
            let is_boss = bosses.contains(&full_name);
            let name = full_name.trim().to_owned();
            let kind = monster_kind(game, row)?;
            let Some(kind) = kind.or_else(|| is_boss.then(|| OTHER.to_owned())) else {
                continue;
            };
            let Some(version) = version(game, row, is_boss)? else {
                continue;
            };
            if is_unused(&name) || HELPERS.contains(&name.as_str()) || is_helper(row)? {
                continue;
            }
            let found_in = || {
                let ids = spawns.area_ids(&full_name).into_iter();
                let mut found_in: Vec<_> = ids.filter_map(|id| places.get(id)).cloned().collect();
                found_in.sort();
                found_in.dedup();
                found_in
            };
            let id = row.str("Id")?;
            let monster = monsters.entry(name.clone()).or_insert_with(|| Monster {
                found_in: found_in(),
                id,
                kind,
                ..Monster::default()
            });
            if !monster.versions.contains(&version) {
                monster.versions.push(version);
            }
            for skill in skills(row)? {
                add_new(&mut monster.skills, skill);
            }
            for area in boss_areas.get(&row.index()).into_iter().flatten() {
                add_new(&mut monster.boss_of, area.clone());
            }
        }
        Ok(Self { monsters })
    }

    /// The table of the monsters in the packs of the area `name` of `kind`.
    pub(super) fn of_area(&self, kind: &str, name: &str) -> Option<ReferenceTable> {
        let place = (name.to_owned(), kind.to_owned());
        let here = self.monsters.iter();
        let here = here.filter(|(_, monster)| monster.found_in.contains(&place));
        let rows: Vec<_> = here
            .map(|(name, monster)| vec![name.clone(), monster.kind.clone()])
            .collect();
        (!rows.is_empty()).then(|| monster_table(rows))
    }

    /// The entries, in the order of their types and names.
    pub(super) fn into_entries(self) -> Vec<ReferenceEntry> {
        let entries = self.monsters.into_iter();
        let mut entries: Vec<_> = entries.map(|(name, monster)| monster.entry(name)).collect();
        entries.sort_by(|a, b| a.kind.cmp(&b.kind));
        entries
    }
}

impl Monster {
    fn entry(self, name: String) -> ReferenceEntry {
        let mut facts: Vec<ReferenceFact> = Vec::new();
        let mut tables = Vec::new();
        if let [version] = &self.versions[..] {
            let stats = STATS.iter().zip(version);
            facts.extend(stats.map(|(label, value)| fact(label, value)));
        } else {
            tables.push(ReferenceTable {
                title: "Versions".to_owned(),
                columns: STATS.map(str::to_owned).to_vec(),
                rows: self.versions.iter().map(|row| row.to_vec()).collect(),
            });
        }
        if !self.skills.is_empty() {
            facts.push(fact("Skills", &join_names(&self.skills)));
        }
        for (title, areas) in [("Boss of", self.boss_of), ("Found in", self.found_in)] {
            if !areas.is_empty() {
                tables.push(ReferenceTable {
                    title: title.to_owned(),
                    columns: ["Area", "Kind"].map(str::to_owned).to_vec(),
                    rows: areas
                        .into_iter()
                        .map(|(area, kind)| vec![area, kind])
                        .collect(),
                });
            }
        }
        ReferenceEntry {
            id: self.id,
            name,
            kind: self.kind,
            text: Vec::new(),
            facts,
            tables,
            art: None,
        }
    }
}

/// The place of each area that a player can visit, by its ID.
fn places(game: Game, dat: &Dat) -> Result<HashMap<String, Place>, String> {
    let mut places = HashMap::new();
    for area in dat.rows("WorldAreas")? {
        let (id, name) = (area.str("Id")?, area.str("Name")?);
        let Some(kind) = area_kind(game, &id).filter(|_| !is_unused(&name)) else {
            continue;
        };
        // The packs of this town are those of all maps.
        let place = if game == Game::Poe2 && name == "The Ziggurat Refuge" {
            ("All maps".to_owned(), MAPS.to_owned())
        } else {
            (name, kind)
        };
        let _ = places.insert(id, place);
    }
    Ok(places)
}

/// The areas of each boss, by its row.
fn boss_areas(
    dat: &Dat,
    places: &HashMap<String, Place>,
) -> Result<HashMap<usize, Vec<Place>>, String> {
    let mut areas: HashMap<usize, Vec<Place>> = HashMap::new();
    for area in dat.rows("WorldAreas")? {
        if let Some(place) = places.get(&area.str("Id")?) {
            for boss in area.links("Bosses", "MonsterVarieties")? {
                add_new(areas.entry(boss.index()).or_default(), place.clone());
            }
        }
    }
    Ok(areas)
}

/// The type of a monster, such as `Beast`. Things that are no monsters have none.
fn monster_kind(game: Game, row: Row<'_>) -> Result<Option<String>, String> {
    let column = match game {
        Game::Poe1 => "Name",
        Game::Poe2 => "Type",
    };
    let category = row.link("MonsterCategory", "MonsterCategories")?;
    category.map(|category| category.str(column)).transpose()
}

/// Whether `row` only acts for another monster, for an area or for the player.
fn is_helper(row: Row<'_>) -> Result<bool, String> {
    let monster_type = row.link("Type", "MonsterTypes")?;
    let is_minion = monster_type.map_or(Ok(false), |kind| kind.flag("IsPlayerMinion"))?;
    let id = row.str("Id")?;
    let tags = row.link_ids("Tags", "Tags")?;
    Ok(is_minion
        || HELPER_FOLDERS.iter().any(|folder| id.contains(folder))
        || tags.iter().any(|tag| tag == HELPER_TAG))
}

/// The names of the skills of a monster that players know.
fn skills(row: Row<'_>) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for effect in row.links("GrantedEffects", "GrantedEffects")? {
        if let Some(skill) = effect.link("ActiveSkill", "ActiveSkills")? {
            let name = skill.str("DisplayName")?.trim().to_owned();
            let is_plain = PLAIN_SKILLS.contains(&name.as_str()) || name.contains('{');
            if !is_plain && !is_unused(&name) {
                add_new(&mut names, name);
            }
        }
    }
    Ok(names)
}

/// The stats of a monster, in the order of [`STATS`]. Life and damage are relative to the usual
/// monster of the same level.
fn version(
    game: Game,
    row: Row<'_>,
    is_boss: bool,
) -> Result<Option<[String; STATS.len()]>, String> {
    let Some(monster_type) = row.link("Type", "MonsterTypes")? else {
        return Ok(None);
    };
    let Some(resistances) = resistances(game, monster_type, is_boss)? else {
        return Ok(None);
    };
    let percent = |value: i32| format!("{value}%");
    let attack_time = f64::from(row.int("AttackDuration")?) / 1000.0;
    Ok(Some([
        percent(row.int("LifeMultiplier")?),
        percent(row.int("DamageMultiplier")?),
        format!("{attack_time} s"),
        resistance_text(resistances),
    ]))
}

/// The resistances that are not zero, such as `40% Fire, 25% Chaos`.
fn resistance_text(values: [i32; ELEMENTS.len()]) -> String {
    let values = values
        .iter()
        .zip(ELEMENTS)
        .filter(|(value, _)| **value != 0);
    let values: Vec<_> = values
        .map(|(value, element)| format!("{value}% {element}"))
        .collect();
    match &values[..] {
        [] => "None".to_owned(),
        values => values.join(", "),
    }
}

/// The resistance to each of [`ELEMENTS`] at the end of the game.
fn resistances(
    game: Game,
    monster_type: Row<'_>,
    is_boss: bool,
) -> Result<Option<[i32; ELEMENTS.len()]>, String> {
    let mut values = [0; ELEMENTS.len()];
    match game {
        Game::Poe1 => {
            let Some(resistances) = monster_type.link("Resistances", "MonsterResistances")? else {
                return Ok(None);
            };
            for (value, element) in values.iter_mut().zip(ELEMENTS) {
                *value = resistances.int(&format!("{element}Merciless"))?;
            }
        }
        Game::Poe2 => {
            // A boss has other values than a rare monster.
            let rarity = if is_boss { "Unique" } else { "Rare" };
            // A monster type can have several sets, which add up.
            for resistances in monster_type.links("Resistances", "MonsterResistances")? {
                for (value, element) in values.iter_mut().zip(ELEMENTS) {
                    let by_level = resistances.ints(&format!("{rarity}{element}"))?;
                    #[expect(clippy::cast_possible_truncation, reason = "a small whole number")]
                    let last = by_level.last().map_or(0, |last| *last as i32);
                    *value += last;
                }
            }
        }
    }
    Ok(Some(values))
}
