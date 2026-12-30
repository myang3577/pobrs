//! The icons that are cut from the tree art: the Distilled Emotions (`PoE` 2) of an anoint
//! recipe, the tattoos (`PoE` 1), and the passives. The oils (`PoE` 1) have UI icons.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{ImageSource, RenderImage, SharedString};
use pob_data_gen::assets::GameAssetManifest;
use pob_session::views::tree::TattooView;
use pob_session::views::tree::nodes::TreeNodeView;
use pob_tree_model::art::TreeArt;
use rustc_hash::FxHashMap;

use super::raster::ArtPixmaps;
use super::tiles::job::render_image;
use crate::assets::asset_path;
use crate::widgets::passive_tooltip::RecipeIngredient;

/// The name of an ingredient as the recipe shows it: a `PoE` 1 oil key without `Oil`.
fn short_name(key: &str) -> &str {
    key.strip_suffix("Oil").unwrap_or(key)
}

/// The UI icon of a `PoE` 1 oil. The tree recipes and the oil icons share the oil keys of GGG's
/// passive tree export, for example `ClearOil`.
fn oil_icon(manifest: &GameAssetManifest, key: &str) -> Option<SharedString> {
    let path = manifest.ui_icons.get(key)?;
    Some(asset_path(manifest.game, path).into())
}

/// The sprites of Distilled Emotions. The tree recipes and these sprites share the
/// `BlightCraftingItems.NameShort` of the emotion, for example `Envy`.
const EMOTION_SPRITES: [&str; 1] = ["oils"];

/// The sprites of the icons that tattoos and runegrafts give to a node, the largest first.
const TATTOO_SPRITES: [&str; 4] = [
    "keystoneActive",
    "notableActive",
    "normalActive",
    "masteryActiveSelected",
];

/// The sprites of the icons of the passives, as an allocated passive shows them. `PoE` 2 has one
/// for all kinds. The gateways of the `PoE` 1 Atlas have their own.
const NODE_SPRITES: [&str; 6] = [
    "normalActive",
    "notableActive",
    "keystoneActive",
    "masteryActiveSelected",
    "skills",
    "wormholeActive",
];

/// Icons that are cut from the sprites of the tree art once, by sprite key.
#[derive(Debug, Default)]
pub(crate) struct SpriteIcons {
    cut: FxHashMap<String, Arc<RenderImage>>,
}

/// The sprite `key` of the first of `categories` that has it, for a draw `size` device pixels
/// large.
pub(crate) fn cut_sprite(
    (art, pixmaps): (&TreeArt, &ArtPixmaps),
    categories: &[&str],
    key: &str,
    size: f32,
) -> Option<Arc<RenderImage>> {
    let sprite = categories
        .iter()
        .find_map(|category| art.ready_sprite(category, key))?;
    let part = pixmaps.part(sprite.image, sprite.rect, (size, size), None)?;
    Some(render_image((*part.pixmap).clone(), true))
}

impl SpriteIcons {
    /// The icon of the sprite `key` of the first of `categories` that has it.
    fn icon(
        &mut self,
        art: (&TreeArt, &ArtPixmaps),
        categories: &[&str],
        key: &str,
    ) -> Option<Arc<RenderImage>> {
        if let Some(icon) = self.cut.get(key) {
            return Some(Arc::clone(icon));
        }
        let icon = cut_sprite(art, categories, key, 32.0)?;
        self.cut.insert(key.to_owned(), Arc::clone(&icon));
        Some(icon)
    }

    /// The icon of the passive `node`.
    pub(crate) fn node(
        &mut self,
        art: (&TreeArt, &ArtPixmaps),
        node: &TreeNodeView,
    ) -> Option<Arc<RenderImage>> {
        let key = node.active_icon.as_ref().or(node.icon.as_ref())?;
        self.icon(art, &NODE_SPRITES, key)
    }

    /// The icon `key` of a passive or a tattoo.
    pub(crate) fn passive_or_tattoo(
        &mut self,
        art: (&TreeArt, &ArtPixmaps),
        key: &str,
    ) -> Option<Arc<RenderImage>> {
        self.icon(art, &NODE_SPRITES, key)
            .or_else(|| self.icon(art, &TATTOO_SPRITES, key))
    }

    /// The ingredients of `recipe` with their icons.
    pub(crate) fn ingredients(
        &mut self,
        recipe: &[String],
        manifest: Option<&GameAssetManifest>,
        art: Option<(&TreeArt, &ArtPixmaps)>,
    ) -> Vec<RecipeIngredient> {
        recipe
            .iter()
            .map(|key| {
                let icon = manifest
                    .and_then(|manifest| oil_icon(manifest, key))
                    .map(ImageSource::from)
                    .or_else(|| {
                        self.icon(art?, &EMOTION_SPRITES, key)
                            .map(ImageSource::from)
                    });
                RecipeIngredient {
                    name: short_name(key).to_owned(),
                    icon,
                }
            })
            .collect()
    }
}

impl super::TreeTab {
    /// The ingredients of `recipe` with their icons: the oil icons of the game, or the Distilled
    /// Emotions of the tree art.
    pub(crate) fn recipe_ingredients(
        &mut self,
        recipe: &[String],
        cx: &gpui::App,
    ) -> Vec<RecipeIngredient> {
        let game = self.session.read(cx).active_game();
        let manifest = self
            .session
            .read(cx)
            .build_session()
            .assets()
            .game_asset_manifest(game)
            .ok()
            .flatten();
        let art = self
            .tree
            .as_ref()
            .and_then(|tree| Some((tree.data.art.as_deref()?, &*tree.data.pixmaps)));
        self.sprite_icons
            .ingredients(recipe, manifest.as_deref(), art)
    }

    /// The icon that each of `tattoos` gives to a node, by [`TattooView::icon`].
    pub(crate) fn tattoo_icons(
        &mut self,
        tattoos: &[TattooView],
    ) -> BTreeMap<String, Arc<RenderImage>> {
        let Some(tree) = &self.tree else {
            return BTreeMap::new();
        };
        let Some(art) = tree.data.art.as_deref() else {
            return BTreeMap::new();
        };
        let art = (art, &*tree.data.pixmaps);
        tattoos
            .iter()
            .filter_map(|tattoo| {
                let icon = self.sprite_icons.icon(art, &TATTOO_SPRITES, &tattoo.icon)?;
                Some((tattoo.icon.clone(), icon))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pob_core::Game;
    use pob_data_gen::assets::GameAssetManifest;
    use pob_data_gen::tree::PassiveTreeData;

    use super::{TATTOO_SPRITES, oil_icon, short_name};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// Every recipe key of the target trees has an oil icon (`PoE` 1) or an `oils` sprite
    /// (`PoE` 2) in the committed art.
    #[test]
    fn every_recipe_key_has_an_icon() -> TestResult {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        for (game, version) in [(Game::Poe1, "3_30"), (Game::Poe2, "1_0")] {
            let manifest =
                GameAssetManifest::from_path(&data.join(format!("assets/{game}/manifest.json")))?;
            let tree =
                PassiveTreeData::from_path(&data.join(format!("tree-{game}-{version}.json")))?;
            let oils = manifest
                .trees
                .get(version)
                .and_then(|art| art.sprites.get("oils"));
            let keys: Vec<&String> = tree.nodes.iter().flat_map(|node| &node.recipe).collect();
            assert!(!keys.is_empty(), "{game} has no recipes");
            for key in keys {
                let found = match game {
                    Game::Poe1 => oil_icon(&manifest, key).is_some(),
                    Game::Poe2 => oils.is_some_and(|sprites| sprites.contains_key(key)),
                };
                assert!(found, "{game} recipe key {key} has no icon");
            }
        }
        Ok(())
    }

    /// Every tattoo and runegraft has a sprite in the committed art of the target tree.
    #[test]
    fn every_tattoo_has_an_icon() -> TestResult {
        #[derive(serde::Deserialize)]
        struct Data {
            tattoos: Vec<Tattoo>,
        }
        #[derive(serde::Deserialize)]
        struct Tattoo {
            icon: String,
        }
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let manifest = GameAssetManifest::from_path(&data.join("assets/poe1/manifest.json"))?;
        let bundle: Data =
            serde_json::from_str(&std::fs::read_to_string(data.join("game-data-poe1.json"))?)?;
        let sprites = &manifest.trees.get("3_30").ok_or("tree art")?.sprites;
        assert!(!bundle.tattoos.is_empty());
        for Tattoo { icon } in bundle.tattoos {
            let found = TATTOO_SPRITES
                .iter()
                .filter_map(|category| sprites.get(*category))
                .any(|sprites| sprites.contains_key(&icon));
            assert!(found, "{icon} has no sprite");
        }
        Ok(())
    }

    #[test]
    fn shortens_the_ingredient_names() {
        assert_eq!(short_name("ClearOil"), "Clear");
        assert_eq!(short_name("Envy"), "Envy");
    }
}
