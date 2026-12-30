//! The portrait of the class or ascendancy of a build.

use std::sync::Arc;

use gpui::{
    App, Asset, Div, ImageCacheError, ObjectFit, RenderImage, SharedString, Window, div, img,
    prelude::*, px,
};
use image::imageops::FilterType;
use image::{DynamicImage, Frame};
use pob_core::Game;
use pob_data_gen::assets::GameAssetManifest;
use rubigo::Theme;

use crate::assets::asset_path;

/// The part of the round `PoE` 2 ascendancy art that shows the figure: the left edge, the top
/// edge, and the size, as fractions of the art.
const POE2_FIGURE: (f32, f32, f32) = (0.24, 0.1, 0.52);
/// The size of a decoded portrait, two times the largest portrait that the app shows. The `PoE` 2
/// art is 1500 pixels wide, so the full images of a page of builds would take 9 MB each.
const DECODED_SIZE: u32 = 136;

/// The art of a portrait.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Portrait {
    path: SharedString,
    /// Whether the art shows the whole figure, so that the portrait shows only a part of it.
    is_full_figure: bool,
}

impl Portrait {
    /// The first portrait that `manifest` has for `names`, the ascendancy and the class of a
    /// build. `PoE` 1 has portraits. `PoE` 2 has the background art of the ascendancy trees.
    #[must_use]
    pub fn of<'a>(
        names: impl IntoIterator<Item = &'a str>,
        manifest: &GameAssetManifest,
    ) -> Option<Self> {
        names
            .into_iter()
            .find_map(|name| Self::named(name, manifest))
    }

    fn named(name: &str, manifest: &GameAssetManifest) -> Option<Self> {
        let game = manifest.game;
        let path = match game {
            Game::Poe1 => manifest.ascendancy_portraits.get(&name.to_lowercase())?,
            Game::Poe2 => {
                let sprite = format!("Classes{name}");
                // An ascendancy can be absent from an old tree version.
                let mut versions = manifest.trees.values().rev();
                &versions
                    .find_map(|art| art.sprites.get("ascendancyBackground")?.get(&sprite))?
                    .sheet
            }
        };
        Some(Self {
            path: asset_path(game, path).into(),
            is_full_figure: game == Game::Poe2,
        })
    }

    /// The decoded image of the file `bytes`, cut to the figure. The portraits of the `PoE` 1
    /// classes are wider than high, so the square is their middle.
    fn decode(&self, bytes: &[u8]) -> Option<Arc<RenderImage>> {
        let mut art = image::load_from_memory(bytes).ok()?;
        if self.is_full_figure {
            art = cut_figure(&art);
        }
        let mut art = art
            .resize_to_fill(DECODED_SIZE, DECODED_SIZE, FilterType::Triangle)
            .into_rgba8();
        // GPUI expects BGRA pixels.
        for pixel in art.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new(vec![Frame::new(art)])))
    }
}

/// The square of the figure in the round art `art`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "The art is about 1500 pixels wide."
)]
fn cut_figure(art: &DynamicImage) -> DynamicImage {
    let (left, top, part) = POE2_FIGURE;
    let at = |fraction: f32| (fraction * art.width() as f32) as u32;
    art.crop_imm(at(left), at(top), at(part), at(part))
}

/// Decodes a portrait in the background. GPUI keeps the image for later frames.
enum PortraitImage {}

impl Asset for PortraitImage {
    type Source = Portrait;
    type Output = Option<Arc<RenderImage>>;

    fn load(
        portrait: Portrait,
        cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let assets = cx.asset_source().clone();
        async move {
            let bytes = assets.load(&portrait.path).ok().flatten()?;
            portrait.decode(&bytes)
        }
    }
}

/// Renders `portrait` in a square of `size` pixels.
pub(crate) fn render_portrait(portrait: Option<&Portrait>, size: f32, theme: &Theme) -> Div {
    let radius = theme.border.radius;
    let art = portrait.cloned().map(|portrait| {
        img(move |window: &mut Window, cx: &mut App| {
            let image = window.use_asset::<PortraitImage>(&portrait, cx)?;
            image.map(Ok::<_, ImageCacheError>)
        })
        .object_fit(ObjectFit::Cover)
        .size_full()
        .rounded(radius)
    });
    div()
        .flex_none()
        .size(px(size))
        .overflow_hidden()
        .rounded(radius)
        .bg(theme.colors.raised)
        .children(art)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{ImageFormat, Rgb, RgbImage};

    use super::{DECODED_SIZE, Portrait};

    #[test]
    fn a_wide_portrait_keeps_its_proportions() {
        // The red sides are outside the square in the middle.
        let art = RgbImage::from_fn(136, 108, |x, _| {
            let is_side = !(10..126).contains(&x);
            Rgb(if is_side { [255, 0, 0] } else { [255; 3] })
        });
        let mut file = Cursor::new(Vec::new());
        assert!(art.write_to(&mut file, ImageFormat::Png).is_ok());
        let portrait = Portrait {
            path: "scion.png".into(),
            is_full_figure: false,
        };
        let image = portrait.decode(file.get_ref());
        let size = image.as_ref().map(|image| image.size(0).map(u32::from));
        assert_eq!(size, Some(gpui::size(DECODED_SIZE, DECODED_SIZE)));
        let pixels = image.as_ref().and_then(|image| image.as_bytes(0));
        assert!(pixels.is_some_and(|pixels| pixels.iter().all(|value| *value == 255)));
    }
}
