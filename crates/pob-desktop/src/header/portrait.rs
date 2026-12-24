//! The portrait of the class or ascendancy of a build.

use gpui::{Div, ObjectFit, SharedString, div, img, prelude::*, px};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use pob_session::BuildView;
use rubigo::Theme;

use super::current_class_name;
use crate::assets::asset_path;

/// The part of the round `PoE` 2 ascendancy art that shows the figure: the left edge, the top
/// edge, and the size, as fractions of the art.
const POE2_FIGURE: (f32, f32, f32) = (0.24, 0.1, 0.52);

/// The art of a portrait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    path: SharedString,
    /// Whether the art shows the whole figure, so that the portrait shows only a part of it.
    is_full_figure: bool,
}

impl Portrait {
    /// The portrait of the ascendancy of `build`, else of its class. `PoE` 1 has portraits.
    /// `PoE` 2 has the background art of the ascendancy trees.
    #[must_use]
    pub fn of(build: &BuildView, manifest: &GameAssetManifest) -> Option<Self> {
        let class = current_class_name(build);
        [build.ascend_class_name.as_deref(), Some(class.as_str())]
            .into_iter()
            .flatten()
            .find_map(|name| Self::named(build, name, manifest))
    }

    fn named(build: &BuildView, name: &str, manifest: &GameAssetManifest) -> Option<Self> {
        let path = match build.game {
            Game::Poe1 => manifest.ascendancy_portraits.get(&name.to_lowercase())?,
            Game::Poe2 => {
                let version = build.tree_version.as_deref()?;
                let art = manifest.trees.get(version)?;
                let sprites = art.sprites.get("ascendancyBackground")?;
                &sprites.get(&format!("Classes{name}"))?.sheet
            }
        };
        Some(Self {
            path: asset_path(build.game, path).into(),
            is_full_figure: build.game == Game::Poe2,
        })
    }
}

/// Renders `portrait` in a square of `size` pixels.
pub(super) fn render_portrait(portrait: Option<&Portrait>, size: f32, theme: &Theme) -> Div {
    let frame = div()
        .debug_selector(|| "header-portrait".to_owned())
        .relative()
        .flex_none()
        .size(px(size))
        .overflow_hidden()
        .rounded(theme.border.radius)
        .bg(theme.colors.raised);
    let Some(portrait) = portrait else {
        return frame;
    };
    let art = img(portrait.path.clone()).object_fit(ObjectFit::Cover);
    if !portrait.is_full_figure {
        return frame.child(art.size_full().rounded(theme.border.radius));
    }
    let (left, top, part) = POE2_FIGURE;
    let scale = size / part;
    frame.child(
        art.absolute()
            .left(px(-left * scale))
            .top(px(-top * scale))
            .size(px(scale)),
    )
}
