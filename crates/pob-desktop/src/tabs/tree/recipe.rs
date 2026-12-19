//! The icons of the oils (`PoE` 1) and Distilled Emotions (`PoE` 2) of an anoint recipe.

use std::sync::Arc;

use gpui::{ImageSource, RenderImage, SharedString};
use pob_data_gen::assets::GameAssetManifest;
use pob_tree_model::art::TreeArt;
use rustc_hash::FxHashMap;

use super::raster::ArtPixmaps;
use super::tiles::job::render_image;
use crate::assets::asset_path;
use crate::widgets::passive_tooltip::RecipeIngredient;

/// The name of an ingredient without `Oil` or `Distilled`, as the recipe shows it.
fn short_name(raw: &str) -> &str {
    let name = raw.trim();
    let name = name.strip_suffix("Oil").unwrap_or(name);
    let name = name
        .get(..9)
        .filter(|head| head.eq_ignore_ascii_case("distilled"))
        .map_or(name, |_| &name[9..]);
    name.trim()
}

/// The UI icon of a `PoE` 1 oil: `ClearOil` for `Clear` or `ClearOil`, in any case.
fn oil_icon(manifest: &GameAssetManifest, raw: &str) -> Option<SharedString> {
    let trimmed = raw.trim();
    let compact: String = trimmed.split_whitespace().collect();
    let pascal = if compact.ends_with("Oil") {
        compact
    } else {
        format!("{compact}Oil")
    };
    let path = manifest
        .ui_icons
        .get(trimmed)
        .or_else(|| manifest.ui_icons.get(&pascal))
        .or_else(|| {
            manifest
                .ui_icons
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(&pascal))
                .map(|(_, path)| path)
        })?;
    Some(asset_path(manifest.game, path).into())
}

/// The icons of Distilled Emotions, cut from the `oils` sprites of the tree art once.
#[derive(Debug, Default)]
pub(crate) struct EmotionIcons {
    cut: FxHashMap<String, Option<Arc<RenderImage>>>,
}

impl EmotionIcons {
    fn icon(&mut self, art: &TreeArt, pixmaps: &ArtPixmaps, raw: &str) -> Option<Arc<RenderImage>> {
        let short = short_name(raw);
        self.cut
            .entry(short.to_owned())
            .or_insert_with(|| {
                let sprite = art
                    .ready_sprite("oils", raw.trim())
                    .or_else(|| art.ready_sprite("oils", short))?;
                let part = pixmaps.part(sprite.image, sprite.rect, (32.0, 32.0), None)?;
                Some(render_image((*part.pixmap).clone(), true))
            })
            .clone()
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
            .map(|raw| {
                let icon = manifest
                    .and_then(|manifest| oil_icon(manifest, raw))
                    .map(ImageSource::from)
                    .or_else(|| {
                        let (art, pixmaps) = art?;
                        self.icon(art, pixmaps, raw).map(ImageSource::from)
                    });
                RecipeIngredient {
                    name: short_name(raw).to_owned(),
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
        self.emotion_icons
            .ingredients(recipe, manifest.as_deref(), art)
    }
}

#[cfg(test)]
mod tests {
    use super::short_name;

    #[test]
    fn shortens_the_ingredient_names() {
        assert_eq!(short_name("ClearOil"), "Clear");
        assert_eq!(short_name("Distilled Envy"), "Envy");
        assert_eq!(short_name(" Despair "), "Despair");
    }
}
