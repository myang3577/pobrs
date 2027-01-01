//! The rows of the unique items.

use std::collections::BTreeSet;

use pob_build::{GameData, UniqueItemOption};

use crate::database::details::foulborn;
use crate::database::mechanics::{charms, timeless, upgrades};
use crate::database::{DatabaseEntry, EntryArt, EntryFilter};
use crate::{BuildSession, SessionError};

/// The key of a unique item. Uniques such as Grand Spectrum share a name.
pub(in crate::database) fn unique_key(name: &str, base_name: &str) -> String {
    format!("{name}, {base_name}")
}

/// The modifier lines of the item text `raw`, without the tags in braces.
pub(in crate::database) fn item_lines(raw: &str) -> Vec<String> {
    raw.lines()
        .skip(3)
        .map(|line| line.rsplit_once('}').map_or(line, |(_, text)| text))
        .map(str::to_owned)
        .collect()
}

/// Whether the item text `raw` has the modifier `line` in one of its variants.
pub(in crate::database) fn has_line(raw: &str, line: &str) -> bool {
    raw.lines().any(|known| known.ends_with(line))
}

/// The uniques of `uniques` with the modifier `line` in one of their variants.
pub(in crate::database) fn uniques_with_line<'a>(
    uniques: &'a [UniqueItemOption],
    line: &'a str,
) -> impl Iterator<Item = &'a UniqueItemOption> {
    let uniques = uniques.iter();
    uniques.filter(move |unique| has_line(&unique.item.raw, line))
}

/// The leagues of `names`, the league text of a unique item.
fn leagues(names: &str) -> impl Iterator<Item = &str> {
    let names = names.split(", ").map(|name| {
        // The data has more than one name for these leagues.
        match name.split_once(' ') {
            Some((league, "Standard" | "Hardcore")) => league,
            None if name == "Settlers" => "Settlers of Kalguur",
            _ => name,
        }
    });
    names.collect::<BTreeSet<_>>().into_iter()
}

pub(super) fn uniques(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let uniques = session.list_uniques(game_data.game)?;
    Ok(uniques
        .into_iter()
        .map(|option| {
            let item = option.item;
            let added_in = item.league.iter().flat_map(|names| leagues(names));
            let added_in = added_in.map(|league| EntryFilter::League(league.to_owned()));
            DatabaseEntry {
                key: unique_key(&item.name, &item.base_name),
                lines: item_lines(&item.raw)
                    .into_iter()
                    .chain(upgrades::names(&item.raw))
                    .chain(charms::empowerment(game_data, &item.name))
                    .chain(foulborn::search_lines(game_data, &item.name))
                    .chain(timeless::search_lines(game_data, &item.raw))
                    .collect(),
                name: item.name,
                detail: item.base_name.clone(),
                filters: std::iter::once(EntryFilter::Kind(item.item_type))
                    .chain(added_in)
                    .collect(),
                group: None,
                level: None,
                legacy_lines: Vec::new(),
                art: EntryArt::Item {
                    raw: item.raw,
                    base_name: item.base_name,
                    base_id: option.base_id,
                },
            }
        })
        .collect())
}
