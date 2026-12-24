//! The class portraits of the saved builds of both games.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Context, Task};
use pob_build::SavedBuildEntry;
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;

use super::BuildsHome;
use crate::header::Portrait;
use crate::header::game_metadata::GAMES;

/// The art manifests of the games of the saved builds. A manifest is large, so it loads in the
/// background.
#[derive(Default)]
pub(super) struct PortraitArt {
    manifests: HashMap<Game, Arc<GameAssetManifest>>,
    loads: HashMap<Game, Task<()>>,
}

impl PortraitArt {
    /// The portrait of `build`, once the art of its game is loaded.
    pub(super) fn of(&self, build: &SavedBuildEntry) -> Option<Portrait> {
        let manifest = self.manifests.get(&build.game?)?;
        let names = [&build.ascend_class_name, &build.class_name];
        Portrait::of(names.into_iter().flatten().map(String::as_str), manifest)
    }
}

impl BuildsHome {
    /// Loads the art of each game that has saved builds and loaded game data.
    pub(super) fn load_portraits(&mut self, cx: &mut Context<Self>) {
        for game in GAMES {
            let is_needed = !self.portraits.loads.contains_key(&game)
                && self.session.read(cx).is_data_loaded(game)
                && self
                    .list
                    .builds
                    .iter()
                    .any(|build| build.game == Some(game));
            if !is_needed {
                continue;
            }
            let load = self.session.read(cx).query(
                move |session| session.assets().game_asset_manifest(game),
                cx,
            );
            let task = cx.spawn(async move |this, cx| {
                // A build without art shows an icon.
                if let Ok(Some(manifest)) = load.await {
                    let _ = this.update(cx, |home, cx| {
                        home.portraits.manifests.insert(game, manifest);
                        cx.notify();
                    });
                }
            });
            self.portraits.loads.insert(game, task);
        }
    }
}
