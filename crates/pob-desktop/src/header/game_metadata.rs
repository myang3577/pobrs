//! Display labels, colors, and logos of `PoE` 1 and `PoE` 2.

use std::sync::{Arc, LazyLock};

use gpui::{Hsla, Image, ImageFormat, Img, img, prelude::*, px, rgb};
use pob_core::Game;

/// The logos of the games, from the icons of their macOS apps. The width is 160 and the height 126.
static LOGOS: LazyLock<[Arc<Image>; 2]> = LazyLock::new(|| {
    let logo = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Webp, bytes.to_vec()));
    [
        logo(include_bytes!("../../icons/poe1.webp")),
        logo(include_bytes!("../../icons/poe2.webp")),
    ]
});
const LOGO_ASPECT: f32 = 160. / 126.;

/// Display label of a game (`"PoE 1"` or `"PoE 2"`).
#[must_use]
pub const fn game_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE 1",
        Game::Poe2 => "PoE 2",
    }
}

/// The color of a game.
#[must_use]
pub fn game_color(game: Game) -> Hsla {
    rgb(match game {
        Game::Poe1 => 0x00e3_b567,
        Game::Poe2 => 0x0074_bfe0,
    })
    .into()
}

/// The logo of a game, `height` pixels high.
#[must_use]
pub fn game_logo(game: Game, height: f32) -> Img {
    let [poe1, poe2] = &*LOGOS;
    let logo = match game {
        Game::Poe1 => poe1,
        Game::Poe2 => poe2,
    };
    img(Arc::clone(logo))
        .w(px(height * LOGO_ASPECT))
        .h(px(height))
        .flex_none()
}

/// Supported games in switcher order.
pub const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];
