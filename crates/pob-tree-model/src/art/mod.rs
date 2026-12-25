//! The art of a tree version: which image and which part of it each sprite is, and which images
//! have loaded.

mod backgrounds;
mod connectors;
mod nodes;
mod rings;
mod tint;

use pob_core::Game;
use pob_data_gen::assets::{ExtraTreeImage, GameAssetManifest, SpriteRect, TreeVersionArt};
use pob_data_gen::tree::Orbits;
use rustc_hash::FxHashMap;

pub(crate) use self::nodes::NodeArt;
pub use self::tint::Tint;
use crate::geometry::Size;
use crate::layout::TreeKind;

/// An image of the art: a sprite sheet or a standalone image. The renderer loads it from
/// [`TreeArt::image_path`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageId(u32);

impl ImageId {
    /// The position of the image in [`TreeArt::images`].
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A part of an image, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// A sprite of a sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    /// The sheet.
    pub image: ImageId,
    /// The part of the sheet.
    pub rect: PixelRect,
    /// The pixel size of the art before the export scaled its sheet down.
    pub original: Size,
}

impl Sprite {
    /// The size of the art in tree units: `2 * radius` across when `radius` is given, else
    /// its pixel size before any downscale of its sheet at the upstream scale of `game`.
    #[must_use]
    pub fn tree_size(&self, game: Game, radius: Option<f64>) -> Size {
        match radius {
            Some(radius) => Size::new(radius * 2.0, radius * 2.0),
            None => self.original.scaled(art_scale(game)),
        }
    }
}

/// Tree units per sprite pixel. Upstream `PoE` 1 draws the `-3` sheets at `1.33` times their
/// pixel size around the center, so 2.66 across. Upstream `PoE` 2 draws full-size art twice its
/// size.
#[must_use]
pub const fn art_scale(game: Game) -> f64 {
    match game {
        Game::Poe1 => 2.66,
        Game::Poe2 => 2.0,
    }
}

/// An image of the art and its pixel size once it has loaded.
#[derive(Debug, Clone, PartialEq)]
struct ImageEntry {
    path: String,
    size: Option<Size>,
}

/// The art of one passive tree version, as upstream loads it for that version, and the load
/// state of its images.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeArt {
    game: Game,
    orbits: Orbits,
    kind: TreeKind,
    images: Vec<ImageEntry>,
    by_path: FxHashMap<String, ImageId>,
    sprites: FxHashMap<String, FxHashMap<String, Sprite>>,
    /// Standalone images by upstream name: those of the version, then the UI icons.
    named: FxHashMap<String, ImageId>,
    connection_art: FxHashMap<String, String>,
    extra_images: Vec<ExtraTreeImage>,
}

impl TreeArt {
    /// The art of tree `version` of `manifest`. `None` when the manifest has no art of the
    /// version: upstream draws each version with its own art.
    #[must_use]
    pub fn new(manifest: &GameAssetManifest, version: &str) -> Option<Self> {
        let art = manifest.trees.get(version)?;
        Some(Self::of_version(
            manifest,
            version,
            TreeKind::Character,
            art,
        ))
    }

    /// The art of Atlas tree `version` of `manifest`. `None` when the manifest has no Atlas art
    /// of the version.
    #[must_use]
    pub fn atlas(manifest: &GameAssetManifest, version: &str) -> Option<Self> {
        let art = manifest.atlas_trees.get(version)?;
        Some(Self::of_version(manifest, version, TreeKind::Atlas, art))
    }

    fn of_version(
        manifest: &GameAssetManifest,
        version: &str,
        kind: TreeKind,
        art: &TreeVersionArt,
    ) -> Self {
        let mut tree = Self {
            game: manifest.game,
            orbits: Orbits::of(manifest.game, version),
            kind,
            images: Vec::new(),
            by_path: FxHashMap::default(),
            sprites: FxHashMap::default(),
            named: FxHashMap::default(),
            connection_art: art
                .connection_art
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
            extra_images: art.extra_images.clone(),
        };
        for (category, sprites) in &art.sprites {
            let table: FxHashMap<String, Sprite> = sprites
                .iter()
                .map(|(key, rect)| (key.clone(), tree.sprite_of(rect)))
                .collect();
            tree.sprites.insert(category.clone(), table);
        }
        for (name, path) in manifest.ui_icons.iter().chain(&art.images) {
            let id = tree.intern(path);
            tree.named.insert(name.clone(), id);
        }
        tree
    }

    fn intern(&mut self, path: &str) -> ImageId {
        if let Some(&id) = self.by_path.get(path) {
            return id;
        }
        let id = ImageId(u32::try_from(self.images.len()).unwrap_or(u32::MAX));
        self.images.push(ImageEntry {
            path: path.to_owned(),
            size: None,
        });
        self.by_path.insert(path.to_owned(), id);
        id
    }

    fn sprite_of(&mut self, rect: &SpriteRect) -> Sprite {
        let image = self.intern(&rect.sheet);
        let original = Size::new(
            f64::from(rect.orig_w.unwrap_or(rect.w)),
            f64::from(rect.orig_h.unwrap_or(rect.h)),
        );
        Sprite {
            image,
            rect: PixelRect {
                x: f64::from(rect.x),
                y: f64::from(rect.y),
                width: f64::from(rect.w),
                height: f64::from(rect.h),
            },
            original,
        }
    }

    /// The game of the art.
    #[must_use]
    pub fn game(&self) -> Game {
        self.game
    }

    /// The kind of tree that the art draws.
    #[must_use]
    pub fn kind(&self) -> TreeKind {
        self.kind
    }

    /// The paths of the images under `assets/{game}/`, by [`ImageId::index`].
    pub fn images(&self) -> impl Iterator<Item = (ImageId, &str)> {
        self.images
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| Some((ImageId(u32::try_from(index).ok()?), &*entry.path)))
    }

    /// The path of `image` under `assets/{game}/`.
    #[must_use]
    pub fn image_path(&self, image: ImageId) -> Option<&str> {
        self.images
            .get(image.index())
            .map(|entry| entry.path.as_str())
    }

    /// Records that `image` has loaded with `size` pixels. Art of an image that has not
    /// loaded is left out of the draw list, or drawn as a plain shape.
    pub fn set_loaded(&mut self, image: ImageId, size: Size) {
        if let Some(entry) = self.images.get_mut(image.index()) {
            entry.size = Some(size);
        }
    }

    /// The pixel size of `image`, once it has loaded.
    #[must_use]
    pub fn loaded_size(&self, image: ImageId) -> Option<Size> {
        self.images.get(image.index()).and_then(|entry| entry.size)
    }

    /// The sprite `key` of `category`, loaded or not.
    #[must_use]
    pub fn sprite(&self, category: &str, key: &str) -> Option<&Sprite> {
        self.sprites.get(category)?.get(key)
    }

    /// Whether `category` has the sprite `key`.
    #[must_use]
    pub fn has_sprite(&self, category: &str, key: &str) -> bool {
        self.sprite(category, key).is_some()
    }

    /// The sprite `key` of `category`, once its sheet has loaded.
    #[must_use]
    pub fn ready_sprite(&self, category: &str, key: &str) -> Option<&Sprite> {
        self.sprite(category, key)
            .filter(|sprite| self.loaded_size(sprite.image).is_some())
    }

    /// The standalone image `name` of the tree version, else of the UI icons.
    #[must_use]
    pub fn named_image(&self, name: &str) -> Option<ImageId> {
        self.named.get(name).copied()
    }

    /// The standalone image `name` and its pixel size, once it has loaded.
    #[must_use]
    pub fn ready_image(&self, name: &str) -> Option<(ImageId, Size)> {
        let id = self.named_image(name)?;
        let size = self.loaded_size(id).filter(|size| !size.is_empty())?;
        Some((id, size))
    }

    /// The connector art name prefix of the tree (`PoE` 2 `connectionArt`) by `default` and
    /// `ascendancy`.
    #[must_use]
    pub fn connection_art(&self, key: &str) -> Option<&str> {
        self.connection_art.get(key).map(String::as_str)
    }

    /// The class illustrations around the tree (`PoE` 1).
    #[must_use]
    pub fn extra_images(&self) -> &[ExtraTreeImage] {
        &self.extra_images
    }
}
