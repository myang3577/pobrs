//! The pictures of the rows of the Database page and of the quick switcher.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::{
    AnyElement, App, Global, IntoElement, RenderImage, SharedString, Window, div, img, prelude::*,
    px,
};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::item_art::ItemArtManifest;
use pob_data_gen::{default_atlas_tree_version, default_tree_version};
use pob_session::BuildSession;
use pob_session::assets::item_art::ItemArtSource;
use pob_session::database::EntryArt;
use pob_tree_model::art::TreeArt;
use pob_tree_model::layout::TreeKind;
use rubigo::Theme;
use rustc_hash::FxHashMap;

use super::asset_path;
use super::item_art::{base_art_path, item_art_asset, item_art_manifest, render_item_art_thumb};
use crate::header::{Portrait, render_portrait};
use crate::tabs::tree::raster::ArtPixmaps;
use crate::tabs::tree::raster::art_cache::{TreeArtCache, VersionArt};
use crate::tabs::tree::recipe::SpriteIcons;

/// The picture of a row or of a filter.
#[derive(Debug, Clone)]
pub(crate) enum RowIcon {
    /// The item art at this GPUI asset path.
    Item(SharedString),
    /// An icon of the tree art.
    Tree(Arc<RenderImage>),
    /// The portrait of a class.
    Portrait(Portrait),
    /// The icon at this GPUI asset path, which all entries of the same type have.
    Kind(SharedString),
    /// The row has no picture.
    None,
}

impl RowIcon {
    /// Whether the picture shows the entry itself. A list does not show the same picture in each
    /// row.
    pub(crate) const fn is_of_entry(&self) -> bool {
        !matches!(self, Self::Kind(_) | Self::None)
    }
}

/// The art of a tree and its images.
pub(crate) type PageTreeArt = (Arc<TreeArt>, Arc<ArtPixmaps>);

/// The art of the tree that has the passives of the database. The open build can have another
/// tree. `None` when the export has no art of it.
pub(crate) fn tree_art(
    session: &BuildSession,
    game: Game,
    cache: &TreeArtCache,
) -> Option<PageTreeArt> {
    let version = default_tree_version(game);
    let VersionArt { art, pixmaps } = cache.art(session.assets(), game, version).ok()?;
    Some((art?, pixmaps))
}

/// The art of the Atlas tree that has the Atlas passives of the database.
fn atlas_art(session: &BuildSession, game: Game, cache: &TreeArtCache) -> Option<PageTreeArt> {
    let version = default_atlas_tree_version(game)?;
    let VersionArt { art, pixmaps } = cache.atlas_art(session.assets(), game, version).ok()?;
    Some((art?, pixmaps))
}

/// The icons that were cut from the tree art, which all windows share. GPUI keeps each image that
/// it drew, so the icon of a passive is cut only once.
#[derive(Debug, Clone, Default)]
pub(crate) struct CutIcons {
    trees: Arc<Mutex<FxHashMap<(Game, TreeKind), SpriteIcons>>>,
}

impl Global for CutIcons {}

/// Finds the pictures of the entries of a game.
pub(crate) struct IconReader<'a> {
    session: &'a BuildSession,
    game: Game,
    item_art: Option<Arc<ItemArtManifest>>,
    assets: Option<Arc<GameAssetManifest>>,
    passives: Option<PageTreeArt>,
    atlas: Option<PageTreeArt>,
    cut: &'a CutIcons,
}

impl<'a> IconReader<'a> {
    /// The reader of the pictures of `game`.
    pub(crate) fn new(
        session: &'a BuildSession,
        game: Game,
        art_cache: &TreeArtCache,
        cut: &'a CutIcons,
    ) -> Self {
        Self {
            session,
            game,
            item_art: item_art_manifest(session, game),
            assets: session.assets().game_asset_manifest(game).ok().flatten(),
            passives: tree_art(session, game, art_cache),
            atlas: atlas_art(session, game, art_cache),
            cut,
        }
    }

    /// The interface icons of the game.
    pub(crate) fn assets(&self) -> Option<&GameAssetManifest> {
        self.assets.as_deref()
    }

    /// The picture `art`.
    pub(crate) fn icon(&self, art: &EntryArt) -> RowIcon {
        let icon = match art {
            EntryArt::Gem { base_id, .. } | EntryArt::Base(base_id) => self
                .item_art
                .as_deref()
                .and_then(|manifest| base_art_path(manifest, base_id))
                .map(RowIcon::Item),
            EntryArt::Item {
                raw,
                base_name,
                base_id,
            } => {
                let source = ItemArtSource {
                    base_name: Some(base_name),
                    base_id: base_id.as_deref(),
                    ..ItemArtSource::text(raw)
                };
                item_art_asset(self.session, self.game, source).map(|art| RowIcon::Item(art.path))
            }
            EntryArt::File(path) => Some(RowIcon::Item(asset_path(self.game, path).into())),
            EntryArt::TreeIcon(key) => self.sprite(TreeKind::Character, key),
            EntryArt::AtlasIcon(key) => self.sprite(TreeKind::Atlas, key),
            EntryArt::Kind(key) => self
                .assets()
                .and_then(|assets| assets.ui_icons.get(key))
                .map(|path| RowIcon::Kind(asset_path(self.game, path).into())),
            EntryArt::None => None,
        };
        icon.unwrap_or(RowIcon::None)
    }

    /// The icon `key` of the art of a tree.
    fn sprite(&self, kind: TreeKind, key: &str) -> Option<RowIcon> {
        let (art, pixmaps) = match kind {
            TreeKind::Character => self.passives.as_ref(),
            TreeKind::Atlas => self.atlas.as_ref(),
        }?;
        let mut trees = self
            .cut
            .trees
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let icons = trees.entry((self.game, kind)).or_default();
        icons
            .passive_or_tattoo((art, pixmaps), key)
            .map(RowIcon::Tree)
    }
}

/// The picture `icon` in a square of `size`.
pub(crate) fn render_icon(
    icon: &RowIcon,
    size: f32,
    window: &Window,
    cx: &mut App,
) -> Option<AnyElement> {
    match icon {
        RowIcon::Item(path) => render_item_art_thumb(path, size, window, cx),
        RowIcon::Tree(icon) => Some(img(Arc::clone(icon)).size(px(size)).into_any_element()),
        RowIcon::Portrait(portrait) => {
            Some(render_portrait(Some(portrait), size, Theme::get(cx)).into_any_element())
        }
        RowIcon::Kind(path) => Some(img(path.clone()).size(px(size)).into_any_element()),
        RowIcon::None => None,
    }
}

/// The picture `icon` in a square of `size`, for a place that has no window.
#[derive(IntoElement)]
pub(crate) struct Picture {
    pub(crate) icon: RowIcon,
    pub(crate) size: f32,
}

impl RenderOnce for Picture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(self.size))
            .children(render_icon(&self.icon, self.size, window, cx))
    }
}
