//! The game art of the options, cut from the art of the passive tree once.

use std::sync::Arc;

use gpui::{Context, RenderImage, Task};
use pob_core::Game;
use pob_data_gen::default_tree_version;
use rustc_hash::FxHashMap;

use super::super::ConfigTab;
use super::super::subject::{art_names, sprite_key};
use crate::tabs::tree::raster::art_cache::TreeArtCache;
use crate::tabs::tree::recipe::cut_sprite;

/// Size of the art of a tile.
pub(super) const ART_SIZE: f32 = 28.;
/// The pixels of a side of the cut art: the art of a tile on a screen with two pixels per point.
const CUT_SIZE: f32 = ART_SIZE * 2.;
/// The sprites of the passives, the largest first. `PoE` 2 has one kind for all of them.
pub(in crate::tabs::config) const CATEGORIES: [&str; 3] =
    ["notableActive", "normalActive", "skills"];

type Images = FxHashMap<&'static str, Arc<RenderImage>>;

/// The art of the options of a game. It has no image until the art has loaded.
#[derive(Default)]
pub(in crate::tabs::config) struct OptionArt {
    game: Option<Game>,
    images: Images,
    _load: Option<Task<()>>,
}

impl OptionArt {
    /// The image of the art `name`.
    pub(super) fn image(&self, name: &str) -> Option<Arc<RenderImage>> {
        self.images.get(name).cloned()
    }
}

impl ConfigTab {
    /// Loads the art of the game of the options when the game changes. The images of the tree
    /// decode in the background, and only the cut art stays.
    pub(super) fn sync_art(&mut self, cx: &mut Context<Self>) {
        let game = self.catalog_game;
        if self.art.game != game {
            self.art = OptionArt {
                game,
                images: Images::default(),
                _load: game.map(|game| self.load_art(game, cx)),
            };
        }
    }

    fn load_art(&self, game: Game, cx: &mut Context<Self>) -> Task<()> {
        let cache = cx.default_global::<TreeArtCache>().clone();
        let request = self.session.read(cx).query(
            move |session| {
                let tree = cache.art(session.assets(), game, default_tree_version(game))?;
                let Some(art) = tree.art else {
                    return Ok(Images::default());
                };
                let art = (&*art, &*tree.pixmaps);
                Ok(art_names(game)
                    .filter_map(|name| {
                        let key = sprite_key(game, name);
                        Some((name, cut_sprite(art, &CATEGORIES, &key, CUT_SIZE)?))
                    })
                    .collect())
            },
            cx,
        );
        cx.spawn(async move |tab, cx| {
            // Without the art, the options keep their line icons.
            let Ok(images) = request.await else {
                return;
            };
            let _ = tab.update(cx, |tab, cx| {
                tab.art.images = images;
                cx.notify();
            });
        })
    }
}
