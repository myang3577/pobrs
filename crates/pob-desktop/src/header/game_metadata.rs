//! Display labels, colors, and emblems of `PoE` 1 and `PoE` 2.

use gpui::{Hsla, Img, SharedString, img, prelude::*, px, rgb};
use pob_core::Game;

use crate::assets::asset_path;

/// The Divine Orb. It is gold in `PoE` 1 and silver in `PoE` 2, so it tells the games apart.
const EMBLEM: &str = "items/Currency/CurrencyModValues.webp";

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

/// The picture of a game, `side` pixels wide.
#[must_use]
pub fn game_emblem(game: Game, side: f32) -> Img {
    img(SharedString::from(asset_path(game, EMBLEM)))
        .size(px(side))
        .flex_none()
}

/// Supported games in switcher order.
pub const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];
