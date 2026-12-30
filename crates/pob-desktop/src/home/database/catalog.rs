//! The entries of a game, with what the rows of the list need to draw them.

use std::sync::Arc;

use gpui::{Hsla, RenderImage, SharedString};
use pob_core::Game;
use pob_data_gen::default_tree_version;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::database::{DatabaseCategory, DatabaseEntry, EntryArt, groups};
use pob_session::{BuildSession, SessionError};
use pob_tree_model::art::TreeArt;

use crate::assets::item_art::{base_art_path, item_art_asset, item_art_manifest};
use crate::tabs::tree::raster::ArtPixmaps;
use crate::tabs::tree::raster::art_cache::{TreeArtCache, VersionArt};
use crate::tabs::tree::recipe::SpriteIcons;
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// The picture of a row.
#[derive(Debug, Clone)]
pub(super) enum RowIcon {
    /// The item art at this GPUI asset path.
    Item(SharedString),
    /// An icon of the tree art.
    Tree(Arc<RenderImage>),
    /// The row has no picture.
    None,
}

/// An entry of the list.
#[derive(Debug)]
pub(super) struct Row {
    pub(super) entry: DatabaseEntry,
    pub(super) icon: RowIcon,
    /// The color of the name, for a gem and a unique item.
    pub(super) color: Option<Hsla>,
}

/// The entries of a category.
#[derive(Debug)]
pub(super) struct CategoryRows {
    pub(super) category: DatabaseCategory,
    /// The kinds of the entries.
    pub(super) groups: Vec<String>,
    pub(super) rows: Vec<Arc<Row>>,
}

impl CategoryRows {
    /// The entries, in the order of the rows.
    pub(super) fn entries(&self) -> impl Iterator<Item = &DatabaseEntry> {
        self.rows.iter().map(|row| &row.entry)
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
        EntryArt::Unique { raw, .. } => Some(item_name_color(raw)),
        EntryArt::Base(_) | EntryArt::TreeIcon(_) | EntryArt::None => None,
    }
}

/// The art of a tree and its images.
pub(super) type PageTreeArt = (Arc<TreeArt>, Arc<ArtPixmaps>);

/// The art of the tree that has the passives of the database. The open build can have another
/// tree. `None` when the export has no art of it.
pub(super) fn tree_art(
    session: &BuildSession,
    game: Game,
    cache: &TreeArtCache,
) -> Option<PageTreeArt> {
    let version = default_tree_version(game);
    let VersionArt { art, pixmaps } = cache.art(session.assets(), game, version).ok()?;
    Some((art?, pixmaps))
}

/// The entries of each category of `game`. `None` while its game data is not loaded.
pub(super) fn load(
    session: &BuildSession,
    game: Game,
    art_cache: &TreeArtCache,
) -> Result<Option<Vec<CategoryRows>>, SessionError> {
    let Some(categories) = session.database_entries(game)? else {
        return Ok(None);
    };
    let manifest = item_art_manifest(session, game);
    let base_icon = |base_id: &str| {
        manifest
            .as_deref()
            .and_then(|manifest| base_art_path(manifest, base_id))
            .map_or(RowIcon::None, RowIcon::Item)
    };
    let tree_art = tree_art(session, game, art_cache);
    let mut tree_icons = SpriteIcons::default();
    let mut icon = |entry: &DatabaseEntry| match &entry.art {
        EntryArt::Gem { base_id, .. } | EntryArt::Base(base_id) => base_icon(base_id),
        EntryArt::Unique { raw, base_id } => {
            let source = ItemArtSource {
                base_name: Some(&entry.detail),
                base_id: base_id.as_deref(),
                ..ItemArtSource::text(raw)
            };
            item_art_asset(session, game, source)
                .map_or(RowIcon::None, |art| RowIcon::Item(art.path))
        }
        EntryArt::TreeIcon(key) => tree_art
            .as_ref()
            .and_then(|(art, pixmaps)| tree_icons.passive_or_tattoo((art, pixmaps), key))
            .map_or(RowIcon::None, RowIcon::Tree),
        EntryArt::None => RowIcon::None,
    };
    let categories = categories.into_iter().map(|category| CategoryRows {
        category: category.category,
        groups: groups(&category.entries),
        rows: category
            .entries
            .into_iter()
            .map(|entry| {
                Arc::new(Row {
                    icon: icon(&entry),
                    color: name_color(&entry),
                    entry,
                })
            })
            .collect(),
    });
    Ok(Some(categories.collect()))
}
