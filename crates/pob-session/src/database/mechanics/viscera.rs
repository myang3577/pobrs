//! The Viscera (`PoE` 1). The modifiers belong to the items of a base and not to the base, so the
//! entry of a base shows its lesser, normal, and greater item.

use std::collections::HashMap;

use pob_build::BaseItemOption;
use pob_core::Game;

use crate::database::entries::{base_key, item_lines};
use crate::database::{DatabaseEntry, EntryArt, EntryCard, EntryDetails, EntryFilter, TextBlock};
use crate::{BuildSession, SessionError};

/// The item type of the Viscera.
pub(in crate::database) const ITEM_TYPE: &str = "Viscera";

/// The items of each base, by the name of the base, with their modifiers.
pub(in crate::database) fn items_by_base(
    session: &BuildSession,
    game: Game,
) -> Result<HashMap<String, Vec<TextBlock>>, SessionError> {
    let mut bases: HashMap<String, Vec<TextBlock>> = HashMap::new();
    for option in session.list_viscera(game)? {
        let lines = item_lines(&option.item.raw);
        let items = bases.entry(option.item.base_name).or_default();
        // The data has some items again under the name of the normal item.
        if !items.iter().any(|item| item.lines == lines) {
            items.push(TextBlock {
                heading: Some(option.item.name),
                lines,
            });
        }
    }
    Ok(bases)
}

/// The entry of `base` with the items `items`.
pub(in crate::database) fn entry(base: BaseItemOption, items: Vec<TextBlock>) -> DatabaseEntry {
    DatabaseEntry {
        key: base_key(base.base_id.as_deref(), &base.name),
        name: base.label,
        detail: base.default_slot.unwrap_or_default(),
        group: Some(base.item_type.clone()),
        level: None,
        filters: vec![EntryFilter::Kind(base.item_type)],
        lines: items
            .into_iter()
            .flat_map(|item| item.heading.into_iter().chain(item.lines))
            .collect(),
        legacy_lines: Vec::new(),
        art: base.base_id.map_or(EntryArt::None, EntryArt::Base),
    }
}

/// The details of `base`. `None` when the game data has no items of it.
pub(in crate::database) fn details(
    session: &BuildSession,
    game: Game,
    base: &BaseItemOption,
) -> Result<Option<EntryDetails>, SessionError> {
    let items = items_by_base(session, game)?.remove(&base.name);
    let slot = base.default_slot.as_ref().map(|slot| TextBlock {
        heading: None,
        lines: vec![format!("Wickerman slot: {slot}")],
    });
    Ok(items.map(|items| EntryDetails {
        card: EntryCard::Text(items.into_iter().chain(slot).collect()),
        sections: Vec::new(),
    }))
}
