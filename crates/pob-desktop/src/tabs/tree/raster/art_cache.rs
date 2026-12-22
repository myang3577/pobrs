//! The art of each tree version, character or Atlas, which the trees of all windows and tabs
//! share, so that each image decodes once while some tree uses it. The art of a version that no
//! tree uses is freed.

use std::sync::{Arc, Mutex, PoisonError, Weak};

use gpui::Global;
use pob_core::Game;
use pob_session::SessionError;
use pob_session::assets::AssetStore;
use pob_tree_model::art::{ImageId, TreeArt};
use pob_tree_model::geometry::Size;
use pob_tree_model::layout::TreeKind;
use rustc_hash::FxHashMap;

use super::ArtPixmaps;

/// The art of a tree version and its images.
#[derive(Debug, Clone)]
pub(crate) struct VersionArt {
    /// The art. `None` when the export has no art of the version.
    pub(crate) art: Option<Arc<TreeArt>>,
    /// The images of the art, which decode on first use.
    pub(crate) pixmaps: Arc<ArtPixmaps>,
}

impl VersionArt {
    fn downgrade(&self) -> HeldArt {
        HeldArt {
            art: self.art.as_ref().map(Arc::downgrade),
            pixmaps: Arc::downgrade(&self.pixmaps),
        }
    }
}

/// A [`VersionArt`] that the cache does not keep alive.
#[derive(Debug)]
struct HeldArt {
    art: Option<Weak<TreeArt>>,
    pixmaps: Weak<ArtPixmaps>,
}

impl HeldArt {
    /// The art, if a tree still uses it.
    fn upgrade(&self) -> Option<VersionArt> {
        let art = match &self.art {
            Some(art) => Some(art.upgrade()?),
            None => None,
        };
        Some(VersionArt {
            art,
            pixmaps: self.pixmaps.upgrade()?,
        })
    }
}

/// A tree version: its game, its kind, and the version, such as `3_30`.
type VersionKey = (Game, TreeKind, String);

/// The art of each tree version that a tree of the process uses.
#[derive(Debug, Clone, Default)]
pub(crate) struct TreeArtCache {
    versions: Arc<Mutex<FxHashMap<VersionKey, HeldArt>>>,
}

impl Global for TreeArtCache {}

impl TreeArtCache {
    /// The art of tree `version` of `game`, read from `assets` when no tree uses it.
    ///
    /// # Errors
    ///
    /// Returns an error if the asset manifest of `game` cannot be read.
    pub(crate) fn art(
        &self,
        assets: &AssetStore,
        game: Game,
        version: &str,
    ) -> Result<VersionArt, SessionError> {
        self.art_of(assets, (game, TreeKind::Character), version)
    }

    /// The art of Atlas tree `version` of `game`, read from `assets` when no tree uses it.
    ///
    /// # Errors
    ///
    /// Returns an error if the asset manifest of `game` cannot be read.
    pub(crate) fn atlas_art(
        &self,
        assets: &AssetStore,
        game: Game,
        version: &str,
    ) -> Result<VersionArt, SessionError> {
        self.art_of(assets, (game, TreeKind::Atlas), version)
    }

    fn art_of(
        &self,
        assets: &AssetStore,
        (game, kind): (Game, TreeKind),
        version: &str,
    ) -> Result<VersionArt, SessionError> {
        // Two trees that read a version at the same time share one art.
        let mut versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (game, kind, version.to_owned());
        if let Some(found) = versions.get(&key).and_then(HeldArt::upgrade) {
            return Ok(found);
        }
        versions.retain(|_, held| held.pixmaps.strong_count() > 0);
        let manifest = assets.game_asset_manifest(game)?;
        let mut art = manifest.and_then(|manifest| match kind {
            TreeKind::Character => TreeArt::new(&manifest, version),
            TreeKind::Atlas => TreeArt::atlas(&manifest, version),
        });
        let pixmaps = art
            .as_mut()
            .map_or_else(ArtPixmaps::default, |art| art_pixmaps(assets, art));
        let read = VersionArt {
            art: art.map(Arc::new),
            pixmaps: Arc::new(pixmaps),
        };
        versions.insert(key, read.downgrade());
        Ok(read)
    }
}

/// Records the size of each image of `art` and returns its images, which decode on first use.
fn art_pixmaps(assets: &AssetStore, art: &mut TreeArt) -> ArtPixmaps {
    let game = art.game();
    let paths: Vec<(ImageId, String)> = art
        .images()
        .map(|(id, path)| (id, path.to_owned()))
        .collect();
    for (id, path) in &paths {
        let size = assets
            .resolve_asset(game, path)
            .ok()
            .and_then(|file| image::image_dimensions(file).ok());
        if let Some((width, height)) = size.filter(|&(width, height)| width > 0 && height > 0) {
            art.set_loaded(*id, Size::new(f64::from(width), f64::from(height)));
        }
    }
    let assets = assets.clone();
    let count = paths.len();
    ArtPixmaps::new(count, move |id| {
        let (_, path) = paths.get(id.index())?;
        assets.decode_sprite_sheet(game, path).ok()
    })
}
