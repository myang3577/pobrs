//! Why the game data of a game did not load, over the import panel of the Builds page.

use gpui::{App, IntoElement, div, prelude::*, px};
use pob_session::settings::DesktopStatus;
use rubigo::{IconName, Panel};

use crate::header::game_metadata::{GAMES, game_label};
use crate::widgets::colors;
use crate::widgets::form::{error_banner, muted};

/// The panel with the errors of the game data and of the settings. `None` when all loaded.
pub(super) fn render_data_status(
    status: Option<&DesktopStatus>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let status = status?;
    let missing: Vec<_> = GAMES
        .into_iter()
        .filter(|game| !status.session_status.loaded_games.contains(game))
        .collect();
    if missing.is_empty() && status.settings_error.is_none() {
        return None;
    }
    let games = missing.into_iter().map(|game| {
        let error = status.restore_errors.iter().find(|err| err.game == game);
        let label = game_label(game);
        let message = error.map_or_else(
            || format!("The game data of {label} is not loaded."),
            |error| format!("The game data of {label} did not load: {}", error.message),
        );
        error_banner(message).debug_selector(move || format!("game-data-error-{game}"))
    });
    Some(
        Panel::new("Something did not load")
            .icon(IconName::TriangleAlert, colors::warn())
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(games)
                    .children(
                        status.settings_error.as_ref().map(|error| {
                            error_banner(format!("The settings did not load: {error}"))
                        }),
                    )
                    .child(muted(
                        "You can open and import builds, but pobrs cannot calculate them without \
                         the game data.",
                        cx,
                    )),
            ),
    )
}
