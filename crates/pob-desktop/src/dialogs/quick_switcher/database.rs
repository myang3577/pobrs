//! The Database groups: the entries of the database of the active game, by name.

use std::sync::Arc;

use pob_core::Game;
use pob_session::database::{CategoryEntries, EntryArt, EntryId};

use super::rows::{SwitcherGroup, SwitcherRow, SwitcherTarget};

/// The rows of the entries of `categories`, the database of `game`.
pub(super) fn database_rows(game: Game, categories: Vec<CategoryEntries>) -> Vec<SwitcherRow> {
    let rows = categories.into_iter().flat_map(|category| {
        let CategoryEntries { category, entries } = category;
        entries.into_iter().map(move |entry| SwitcherRow {
            key: format!("database:{game:?}:{category:?}:{}", entry.key).into(),
            title: entry.name.into(),
            detail: Some(entry.detail)
                .filter(|detail| !detail.is_empty())
                .map(Into::into),
            keys: None,
            art: (entry.art != EntryArt::None).then(|| Arc::new(entry.art)),
            group: SwitcherGroup::Database(category),
            target: SwitcherTarget::Database(EntryId {
                category,
                key: entry.key,
            }),
        })
    });
    rows.collect()
}
