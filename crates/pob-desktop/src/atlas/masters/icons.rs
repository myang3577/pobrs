//! The icons of the Atlas Master keystones, cropped from the `masterKeystones` sprites of the
//! Atlas art.

use std::sync::Arc;

use gpui::{App, RenderImage, Task};
use pob_data_gen::assets::GameAssetManifest;
use pob_data_gen::tree::atlas::AtlasTreeData;
use pob_session::assets::resolvers::resolve_atlas_sprite;
use pob_session::assets::{AssetStore, RgbaImage};
use rustc_hash::FxHashMap;

use crate::assets::sprite_image;

/// The sprite category of the Master keystone icons in the Atlas art.
const MASTER_KEYSTONE_SPRITES: &str = "masterKeystones";

/// The Master keystone icons of one Atlas tree, by icon path. A tree without Masters, or an
/// export without their art, has none, and the keystones show without icons.
#[derive(Default)]
pub(crate) struct MasterIcons {
    images: FxHashMap<String, Arc<RenderImage>>,
}

impl MasterIcons {
    /// Reads the icons of the Masters of `tree` from `assets` on a background thread.
    pub(crate) fn load(tree: Arc<AtlasTreeData>, assets: AssetStore, cx: &App) -> Task<Self> {
        cx.background_executor().spawn(async move {
            let game = tree.tree.game;
            let Some(manifest) = assets.game_asset_manifest(game).ok().flatten() else {
                return Self::default();
            };
            Self::new(&tree, &manifest, |sheet| {
                assets.decode_sprite_sheet(game, sheet).ok()
            })
        })
    }

    /// The icons of the Masters of `tree` in the art of `manifest`, with each sprite sheet that
    /// `decode` reads once.
    fn new(
        tree: &AtlasTreeData,
        manifest: &GameAssetManifest,
        decode: impl Fn(&str) -> Option<RgbaImage>,
    ) -> Self {
        let mut sheets = FxHashMap::default();
        let mut images = FxHashMap::default();
        let version = &tree.tree.tree_version;
        let paths = tree
            .masters
            .iter()
            .flat_map(|master| &master.keystones)
            .flat_map(|keystone| [&keystone.icon, &keystone.icon_active]);
        for path in paths {
            let Some(rect) = resolve_atlas_sprite(manifest, version, MASTER_KEYSTONE_SPRITES, path)
            else {
                continue;
            };
            let sheet = sheets
                .entry(rect.sheet.clone())
                .or_insert_with(|| decode(&rect.sheet));
            if let Some(image) = sheet.as_ref().and_then(|sheet| sprite_image(sheet, rect)) {
                images.insert(path.clone(), image);
            }
        }
        Self { images }
    }

    /// The icon of the icon path `path`, if the art has it.
    #[must_use]
    pub(crate) fn get(&self, path: &str) -> Option<Arc<RenderImage>> {
        self.images.get(path).cloned()
    }
}

#[cfg(test)]
mod tests {
    use pob_data_gen::assets::GameAssetManifest;
    use pob_data_gen::tree::atlas::AtlasTreeData;
    use pob_session::assets::RgbaImage;
    use pob_session::settings::bundled_data::development_data_dir;

    use super::MasterIcons;

    #[test]
    fn every_master_keystone_has_both_icons_in_the_committed_art() {
        let data = development_data_dir();
        let tree = AtlasTreeData::from_path(&data.join("atlas-poe2-1_0.json"));
        let art = data.join("assets/poe2");
        let manifest = GameAssetManifest::from_path(&art.join("manifest.json"));
        let (Ok(tree), Ok(manifest)) = (tree, manifest) else {
            unreachable!("the committed PoE 2 Atlas tree and art manifest read");
        };
        let icons = MasterIcons::new(&tree, &manifest, |sheet| {
            let image = image::open(art.join(sheet)).ok()?.into_rgba8();
            Some(RgbaImage {
                width: image.width(),
                height: image.height(),
                pixels: image.into_raw(),
            })
        });
        let keystones: Vec<_> = tree.masters.iter().flat_map(|m| &m.keystones).collect();
        assert_eq!(keystones.len(), 36);
        for keystone in keystones {
            assert!(icons.get(&keystone.icon).is_some(), "{}", keystone.icon);
            assert!(
                icons.get(&keystone.icon_active).is_some(),
                "{}",
                keystone.icon_active
            );
        }
    }
}
