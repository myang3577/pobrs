//! The achievements and the challenges of the leagues.

use std::collections::HashMap;

use pob_core::Game;

use super::super::{is_unused, lines, named, table};
use crate::extract::skills::dat::Dat;
use crate::reference::{ReferenceEntry, ReferenceTable};

const ACHIEVEMENTS: &str = "Achievements";
const EVENTS: &str = "Events";

/// The challenges of the first leagues, whose IDs do not name the league.
const FIRST_SETS: &[(i32, &str)] = &[
    (1, "Anarchy and Onslaught"),
    (3, "Domination and Nemesis"),
    (5, "Ambush and Invasion"),
    (6, "Rampage and Beyond"),
    (7, "Torment and Bloodlines"),
    (8, "Torment and Bloodlines (One Month)"),
    (9, "Torment and Bloodlines (One Month, Hardcore)"),
    (10, "Warbands and Tempest"),
];

/// The names of the leagues whose IDs start with another word.
const LEAGUES: &[(&str, &str)] = &[
    ("Lake", "Kalandra"),
    ("Ancestral", "Ancestor"),
    ("Azmeri", "Affliction"),
    ("Settlers", "Settlers of Kalguur"),
    ("Mercenary", "Mercenaries of Trarthus"),
    ("Chayula", "Keepers of the Flame"),
];

/// The achievements of the game, then the challenges of each league, the newest league first, and
/// those of short events.
pub(super) fn achievements(game: Game, dat: &Dat) -> Result<Vec<ReferenceEntry>, String> {
    let mut parts = parts(dat)?;
    let mut kinds: HashMap<i32, String> = HashMap::new();
    let mut entries = Vec::new();
    for row in dat.rows("Achievements")? {
        let id = row.str("Id")?;
        let set = row.int("SetId")?;
        let kind = kinds.entry(set).or_insert_with(|| kind(game, set, &id));
        let objective = lines(&row.str("Objective")?);
        let name = row.str("Description")?;
        let name = if name.is_empty() {
            objective.join(" ")
        } else {
            name
        };
        // `PoE` 2 still has an achievement of `PoE` 1.
        if is_unused(&name) || (game == Game::Poe2 && id.starts_with("Perandus")) {
            continue;
        }
        let parts = parts.remove(&row.index()).unwrap_or_default();
        let place = match kind.as_str() {
            ACHIEVEMENTS => 0,
            EVENTS => 2,
            _ => 1,
        };
        let entry = ReferenceEntry {
            text: [objective]
                .into_iter()
                .filter(|lines| !lines.is_empty())
                .collect(),
            tables: parts_table(parts).into_iter().collect(),
            ..named(id, &name, kind)
        };
        entries.push(((place, -set), entry));
    }
    Ok(in_order(entries))
}

/// The parts of each achievement, by its row.
fn parts(dat: &Dat) -> Result<HashMap<usize, Vec<Vec<String>>>, String> {
    let mut parts: HashMap<usize, Vec<Vec<String>>> = HashMap::new();
    for item in dat.rows("AchievementItems")? {
        let name = item.str("Name")?;
        let times = item.int("CompletionsRequired")?.max(1);
        if let Some(whole) = item.link("AchievementsKey", "Achievements")?
            && !is_unused(&name)
        {
            let row = vec![name, times.to_string()];
            parts.entry(whole.index()).or_default().push(row);
        }
    }
    // One part repeats the name of the achievement.
    parts.retain(|_, rows| rows.len() > 1 || rows[0][1] != "1");
    Ok(parts)
}

/// The table of `parts`, with the times that each needs when one needs more than one.
fn parts_table(mut parts: Vec<Vec<String>>) -> Option<ReferenceTable> {
    if parts.iter().any(|row| row[1] != "1") {
        return table("Parts", &["Part", "Times"], parts);
    }
    for row in &mut parts {
        row.truncate(1);
    }
    table("Parts", &["Part"], parts)
}

/// The place of an achievement: first its group, then its set.
type Place = (i32, i32);

fn in_order(mut entries: Vec<(Place, ReferenceEntry)>) -> Vec<ReferenceEntry> {
    // A league can have several sets. They are at the place of the newest one.
    let mut places = HashMap::new();
    for ((group, set), entry) in &entries {
        let place = places.entry(entry.kind.clone()).or_insert((*group, *set));
        *place = (*place).min((*group, *set));
    }
    entries.sort_by_cached_key(|(_, entry)| (places.get(&entry.kind).copied(), entry.kind.clone()));
    let mut all: Vec<ReferenceEntry> = Vec::new();
    for (_, entry) in entries {
        // The events had the same challenges again.
        let is_known = all.iter().any(|known| {
            let is_same = known.name == entry.name && known.kind == entry.kind;
            is_same && known.text == entry.text && known.tables == entry.tables
        });
        if !is_known {
            all.push(entry);
        }
    }
    all
}

/// The kind of the achievements of the set `set`, from the ID of its first one.
pub(super) fn kind(game: Game, set: i32, first_id: &str) -> String {
    if game == Game::Poe2 {
        return match first_id.get(..3).map(str::as_bytes) {
            // The ID starts with the patch, such as `050`.
            Some(&[a, b, c]) if [a, b, c].iter().all(u8::is_ascii_digit) => {
                let [a, b, c] = [a, b, c].map(char::from);
                format!("Patch {a}.{b}.{c}")
            }
            _ => ACHIEVEMENTS.to_owned(),
        };
    }
    if set == 2 {
        return ACHIEVEMENTS.to_owned();
    }
    if let Some((_, name)) = FIRST_SETS.iter().find(|(known, _)| *known == set) {
        return (*name).to_owned();
    }
    if first_id.contains("Event") || first_id.contains("202") {
        return EVENTS.to_owned();
    }
    let word = first_word(first_id);
    let known = LEAGUES.iter().find(|(id, _)| *id == word);
    let league = known.map_or(word, |(_, name)| *name);
    if first_id[word.len()..].starts_with("Ruthless") {
        format!("{league} (Ruthless)")
    } else {
        league.to_owned()
    }
}

/// The first word of an ID such as `HeistPreparedForBattle`.
fn first_word(id: &str) -> &str {
    let end = id.char_indices().skip(1);
    let mut end = end.filter(|(_, character)| !character.is_ascii_lowercase());
    end.next().map_or(id, |(end, _)| &id[..end])
}
