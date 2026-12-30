//! The runes (`PoE` 2) whose text names other content: Aldur's Legacy, which turns a unique item
//! into a rune, and the runes that add modifiers to the pool of an item.

use std::collections::BTreeMap;

use pob_build::{AffixGroupOption, GameData, source_affixes};
use pob_data_gen::game_data::{AffixSource, RuneDef};

use super::add_to_group;
use crate::database::details::modifiers::affix_section;
use crate::database::entries::{title_case, unique_key};
use crate::database::{
    DatabaseCategory, DetailSection, EffectGroup, EntryEffect, EntryId, EntryLink, SectionBody,
    TextBlock,
};
use crate::{BuildSession, SessionError};

/// The line of the rune that creates the legacy runes.
const CREATES_LEGACY: &str = "When socketed into a Unique Kalguuran or Ezomyte item, destroys the \
                              item to create a Rune imbued with that item's power";

/// Whether `rune` has the modifier `line`.
fn has_line(rune: &RuneDef, line: &str) -> bool {
    let mut lines = rune.slots.iter().flat_map(|slot| &slot.lines);
    lines.any(|known| known == line)
}

/// The name of the unique item that becomes `rune`. `None` for a rune that is not a legacy rune.
pub(super) fn legacy_of(rune: &RuneDef) -> Option<&str> {
    rune.name.strip_prefix("Legacy of ")
}

/// The effects of the legacy runes of `game_data` that `is_shown` accepts by the name of their
/// unique item, by the items that they fit.
fn legacy_groups(game_data: &GameData, is_shown: impl Fn(&str) -> bool) -> Vec<EffectGroup> {
    let mut groups: Vec<EffectGroup> = Vec::new();
    let runes = game_data.data.runes.iter();
    for rune in runes.filter(|rune| legacy_of(rune).is_some_and(&is_shown)) {
        // A legacy rune has the same effect in each of its item types.
        let Some(slot) = rune.slots.first() else {
            continue;
        };
        let bonded = (!slot.bonded.is_empty()).then(|| TextBlock {
            heading: Some("Bonded".to_owned()),
            lines: slot.bonded.clone(),
        });
        let effect = TextBlock {
            heading: None,
            lines: slot.lines.clone(),
        };
        let row = EntryEffect {
            entry: EntryLink {
                id: EntryId {
                    category: DatabaseCategory::Runes,
                    key: rune.base_id.clone(),
                },
                name: rune.name.clone(),
            },
            effects: std::iter::once(effect).chain(bonded).collect(),
        };
        let slots: Vec<String> = rune
            .slots
            .iter()
            .map(|slot| title_case(&slot.slot))
            .collect();
        add_to_group(&mut groups, slots.join(", "), row);
    }
    groups
}

/// The rune that the unique item `name` becomes. `None` for a unique without one.
pub(in crate::database) fn legacy_rune(game_data: &GameData, name: &str) -> Option<DetailSection> {
    let groups = legacy_groups(game_data, |unique| unique == name);
    (!groups.is_empty()).then(|| DetailSection {
        title: "Legacy rune".to_owned(),
        body: SectionBody::Effects {
            note: Some("Aldur's Legacy destroys this item to create the rune.".to_owned()),
            groups,
        },
    })
}

/// The unique item that becomes `rune`, and the rune that creates it.
fn origin(
    session: &BuildSession,
    game_data: &GameData,
    rune: &RuneDef,
) -> Result<Vec<DetailSection>, SessionError> {
    let Some(name) = legacy_of(rune) else {
        return Ok(Vec::new());
    };
    let uniques = session.list_uniques(game_data.game)?;
    let uniques = uniques.into_iter().map(|unique| unique.item);
    let uniques = uniques
        .filter(|item| item.name == name)
        .map(|item| (unique_key(&item.name, &item.base_name), item.name));
    let runes = game_data.data.runes.iter();
    let creators = runes
        .filter(|rune| has_line(rune, CREATES_LEGACY))
        .map(|rune| (rune.base_id.clone(), rune.name.clone()));
    let sections = [
        DetailSection::links("Created from", DatabaseCategory::Uniques, uniques),
        DetailSection::links("Created with", DatabaseCategory::Runes, creators),
    ];
    Ok(sections.into_iter().flatten().collect())
}

/// The names of the pools of modifiers that `rune` unlocks, for example `Marksman`.
fn pools(rune: &RuneDef) -> Vec<&str> {
    let lines = rune.slots.iter().flat_map(|slot| &slot.lines);
    let mut pools: Vec<&str> = lines
        .filter_map(|line| line.strip_prefix("Can roll ")?.strip_suffix(" modifiers"))
        .collect();
    // The rune has the line for each of its item types.
    pools.dedup();
    pools
}

/// The modifiers of the pool `name`.
fn pool_affixes(game_data: &GameData, name: &str) -> Vec<AffixGroupOption> {
    let tag = name.to_lowercase();
    source_affixes(game_data, AffixSource::RuneInfluenced, Some(&tag))
}

/// The modifiers that `rune` unlocks, for a search.
pub(in crate::database) fn search_lines(game_data: &GameData, rune: &RuneDef) -> Vec<String> {
    let groups = pools(rune)
        .into_iter()
        .flat_map(|name| pool_affixes(game_data, name));
    groups.map(|group| group.display_label).collect()
}

/// The sections of `rune`: the legacy runes that it creates or its own origin, and the modifiers
/// that it unlocks.
pub(in crate::database) fn sections(
    session: &BuildSession,
    game_data: &GameData,
    rune: &RuneDef,
) -> Result<Vec<DetailSection>, SessionError> {
    let created = has_line(rune, CREATES_LEGACY).then(|| DetailSection {
        title: "Runes that it can create".to_owned(),
        body: SectionBody::Effects {
            note: None,
            groups: legacy_groups(game_data, |_| true),
        },
    });
    let unlocked = pools(rune).into_iter().filter_map(|name| {
        let groups = pool_affixes(game_data, name);
        let title = format!("{name} modifiers");
        (!groups.is_empty())
            .then(|| affix_section(game_data, &title, None, groups, &BTreeMap::new()))
    });
    let origin = origin(session, game_data, rune)?;
    Ok(created.into_iter().chain(origin).chain(unlocked).collect())
}
