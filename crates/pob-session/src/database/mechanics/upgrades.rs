//! Links between the uniques that name each other in their source and upgrade lines.

use pob_build::UniqueItemOption;
use pob_core::Game;

use crate::database::entries::unique_key;
use crate::database::{DatabaseCategory, DetailSection};

const FROM: &str = "Source: Upgraded from ";
const TO: &str = "Upgrade: Upgrades to ";

/// Only the unique in an upgrade line is a link. Other sources can name a boss.
fn targets<'a>(raw: &'a str, prefix: &'static str) -> impl Iterator<Item = &'a str> {
    raw.lines().filter_map(move |line| {
        let source = line.strip_prefix(prefix)?;
        let name = source.strip_prefix("unique{")?;
        name.split_once('}').map(|(name, _)| name)
    })
}

pub(in crate::database) fn names(raw: &str) -> impl Iterator<Item = String> {
    targets(raw, FROM)
        .chain(targets(raw, TO))
        .map(str::to_owned)
}

pub(in crate::database) fn sections(
    game: Game,
    uniques: &[UniqueItemOption],
    raw: &str,
) -> Vec<DetailSection> {
    if game != Game::Poe1 {
        return Vec::new();
    }
    let links = |prefix| {
        targets(raw, prefix).filter_map(|name| {
            let item = &uniques.iter().find(|unique| unique.item.name == name)?.item;
            Some((unique_key(&item.name, &item.base_name), item.name.clone()))
        })
    };
    [
        DetailSection::links("Upgraded from", DatabaseCategory::Uniques, links(FROM)),
        DetailSection::links("Upgrades to", DatabaseCategory::Uniques, links(TO)),
    ]
    .into_iter()
    .flatten()
    .collect()
}
