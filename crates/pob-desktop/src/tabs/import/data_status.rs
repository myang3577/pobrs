//! Game data load status and errors on the Import/Export tab.

use gpui::{Div, FontWeight, div, prelude::*, px};
use pob_core::Game;
use pob_workbench::settings::DesktopStatus;

use crate::header::game_metadata::{GAMES, game_label};
use crate::widgets::colors;
use crate::widgets::form::error_banner;

pub(super) fn render_data_status(status: Option<&DesktopStatus>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .children(GAMES.map(|game| render_game_status(game, status)))
}

fn render_game_status(game: Game, status: Option<&DesktopStatus>) -> Div {
    let label = game_label(game);
    let loaded = status.is_some_and(|s| s.session_status.loaded_games.contains(&game));
    let restore_error = status
        .and_then(|s| s.restore_errors.iter().find(|error| error.game == game))
        .map(|error| format!("The {label} game data did not load: {}", error.message));
    let (badge, color) = if loaded {
        ("Loaded", colors::ok())
    } else if status.is_none() {
        ("Loading…", colors::warn())
    } else {
        ("Not Loaded", colors::warn())
    };

    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(div().font_weight(FontWeight::MEDIUM).child(label))
                .child(
                    div()
                        .px(px(9.6))
                        .py(px(2.4))
                        .border_1()
                        .border_color(color)
                        .text_color(color)
                        .text_size(px(11.9))
                        .child(badge),
                ),
        )
        .when_some(restore_error, |el, message| {
            el.child(
                error_banner(message).debug_selector(move || format!("game-data-error-{game}")),
            )
        })
}
