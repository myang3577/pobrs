//! The entries of a game, with what the rows of the list need to draw them.

use std::sync::Arc;

use gpui::Hsla;
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::database::{DatabaseCategory, DatabaseEntry, EntryArt, EntryFilter, filters};
use pob_session::{BuildSession, SessionError};

use crate::assets::row_icon::{CutIcons, IconReader, RowIcon};
use crate::header::Portrait;
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// An entry of the list.
#[derive(Debug)]
pub(super) struct Row {
    pub(super) entry: DatabaseEntry,
    pub(super) icon: RowIcon,
    /// The color of the name, for a gem and a unique item.
    pub(super) color: Option<Hsla>,
}

/// A filter of a category with an example of its entries.
#[derive(Debug)]
pub(super) struct FilterRows {
    pub(super) filter: EntryFilter,
    /// The number of entries that pass.
    pub(super) count: usize,
    /// The picture of a base item of the highest level, or of the first entry with one. A class has
    /// its portrait.
    pub(super) icon: RowIcon,
    /// The color of the name of that entry.
    pub(super) color: Option<Hsla>,
}

/// The entries of a category.
#[derive(Debug)]
pub(super) struct CategoryRows {
    pub(super) category: DatabaseCategory,
    /// The picture of the category.
    pub(super) icon: RowIcon,
    pub(super) filters: Vec<FilterRows>,
    pub(super) rows: Vec<Arc<Row>>,
}

impl CategoryRows {
    /// The entries, in the order of the rows.
    pub(super) fn entries(&self) -> impl Iterator<Item = &DatabaseEntry> {
        self.rows.iter().map(|row| &row.entry)
    }

    /// The filter `filter`, when an entry passes it.
    pub(super) fn filter(&self, filter: &EntryFilter) -> Option<&FilterRows> {
        self.filters.iter().find(|choice| choice.filter == *filter)
    }

    /// The row of the entry `key`.
    pub(super) fn row(&self, key: &str) -> Option<&Arc<Row>> {
        self.rows.iter().find(|row| row.entry.key == key)
    }
}

/// The color of the name of `entry`.
fn name_color(entry: &DatabaseEntry) -> Option<Hsla> {
    match &entry.art {
        EntryArt::Gem { color, .. } => {
            let plain = Hsla::default();
            Some(colors::gem_color(Some(color), plain)).filter(|color| *color != plain)
        }
        EntryArt::Item { raw, .. } => Some(item_name_color(raw)),
        EntryArt::Base(_)
        | EntryArt::File(_)
        | EntryArt::TreeIcon(_)
        | EntryArt::AtlasIcon(_)
        | EntryArt::Kind(_)
        | EntryArt::None => None,
    }
}

/// The entries of each category of `game`. `None` while its game data is not loaded.
pub(super) fn load(
    session: &BuildSession,
    game: Game,
    art_cache: &TreeArtCache,
    cut: &CutIcons,
) -> Result<Option<Vec<CategoryRows>>, SessionError> {
    let Some(categories) = session.database_entries(game)? else {
        return Ok(None);
    };
    let icons = IconReader::new(session, game, art_cache, cut);
    let categories = categories.into_iter().map(|category| {
        let mut filters: Vec<_> = filters(&category.entries).into_iter().collect();
        if matches!(category.category, DatabaseCategory::Reference(_)) {
            // The kinds of the reference data have an order.
            filters.sort_by_key(|(_, passing)| passing.first().copied());
        }
        let rows: Vec<Arc<Row>> = category
            .entries
            .into_iter()
            .map(|entry| {
                Arc::new(Row {
                    icon: icons.icon(&entry.art),
                    color: name_color(&entry),
                    entry,
                })
            })
            .collect();
        CategoryRows {
            category: category.category,
            icon: icons.icon(&category.category.art(game)),
            filters: filters
                .into_iter()
                .map(|(filter, passing)| {
                    let passing: Vec<&Row> = passing.iter().map(|&index| &*rows[index]).collect();
                    filter_rows(filter, &passing, icons.assets())
                })
                .collect(),
            rows,
        }
    });
    Ok(Some(categories.collect()))
}

/// The filter `filter`, which the entries of `rows` pass.
fn filter_rows(
    filter: EntryFilter,
    rows: &[&Row],
    assets: Option<&GameAssetManifest>,
) -> FilterRows {
    // The last one of several maximums is the first one of the list.
    let example = rows
        .iter()
        .rev()
        .filter(|row| !matches!(row.icon, RowIcon::None))
        .max_by_key(|row| row.entry.level)
        .or_else(|| rows.first());
    let icon = match &filter {
        EntryFilter::Class(class) => {
            // The detail of a passive of a class is its ascendancy, whose art replaces absent art
            // of the class.
            let ascendancies = rows.iter().map(|row| row.entry.detail.as_str());
            let names = std::iter::once(class.as_str()).chain(ascendancies);
            assets
                .and_then(|manifest| Portrait::of(names, manifest))
                .map_or(RowIcon::None, RowIcon::Portrait)
        }
        // These have no picture of their own, and different entries have them.
        EntryFilter::Tag(_)
        | EntryFilter::Ascendancy(_)
        | EntryFilter::League(_)
        | EntryFilter::GemTier { .. } => RowIcon::None,
        EntryFilter::Kind(_) | EntryFilter::Attribute(_) | EntryFilter::Tree(_) => {
            example.map_or(RowIcon::None, |row| row.icon.clone())
        }
    };
    FilterRows {
        count: rows.len(),
        icon,
        color: example.and_then(|row| row.color),
        filter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_of_a_filter_is_the_first_base_of_the_highest_level() {
        let row = |path: &'static str, level| Row {
            entry: DatabaseEntry {
                key: path.to_owned(),
                name: path.to_owned(),
                detail: String::new(),
                group: None,
                level,
                filters: Vec::new(),
                lines: Vec::new(),
                legacy_lines: Vec::new(),
                art: EntryArt::None,
            },
            icon: if path.is_empty() {
                RowIcon::None
            } else {
                RowIcon::Item(path.into())
            },
            color: None,
        };
        let shown = |rows: &[Row]| {
            let rows: Vec<&Row> = rows.iter().collect();
            let filter = EntryFilter::Kind("Crossbow".to_owned());
            match filter_rows(filter, &rows, None).icon {
                RowIcon::Item(path) => Some(path.to_string()),
                _ => None,
            }
        };
        let bases = [
            row("makeshift", Some(38)),
            row("", Some(80)),
            row("infernal", Some(77)),
            row("gemini", Some(77)),
        ];
        assert_eq!(shown(&bases).as_deref(), Some("infernal"));
        let others = [row("", None), row("first", None), row("second", None)];
        assert_eq!(shown(&others).as_deref(), Some("first"));
    }
}
