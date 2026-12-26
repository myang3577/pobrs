//! The switch between `PoE` 1 and `PoE` 2 at the top of the rail.

use gpui::{Div, FontWeight, IntoElement, Role, Styled, WeakEntity, div, prelude::*, px};
use pob_core::Game;
use rubigo::{FocusableRow, TextTooltip, Theme};

use super::{RailState, dirty_dot};
use crate::app::DesktopApp;
use crate::header::game_metadata::{GAMES, game_color, game_logo};

const LOGO_PX: f32 = 34.;
/// The height of a logo on the collapsed rail.
const COLLAPSED_LOGO_PX: f32 = 22.;

/// Renders the switch. A click on the other game switches to it.
pub(super) fn render_games(
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_none()
        .when(!state.expanded, Styled::flex_col)
        .gap(px(2.))
        .p(px(3.))
        .mb(px(8.))
        .rounded(theme.border.panel_radius)
        .bg(theme.colors.surface)
        .children(
            GAMES
                .into_iter()
                .zip(state.dirty_games)
                .map(|(game, dirty)| render_game(game, dirty, state, app, theme)),
        )
}

/// The element ID and the number of `game` on the switch.
const fn segment(game: Game) -> (&'static str, &'static str) {
    match game {
        Game::Poe1 => ("rail-game-poe1", "1"),
        Game::Poe2 => ("rail-game-poe2", "2"),
    }
}

fn render_game(
    game: Game,
    dirty: bool,
    state: &RailState<'_>,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> impl IntoElement {
    let (id, number) = segment(game);
    let name = game.display_name();
    let app = app.clone();
    let (active, expanded) = (game == state.game, state.expanded);
    let logo = game_logo(game, if expanded { LOGO_PX } else { COLLAPSED_LOGO_PX });
    let dot = || dirty.then(|| dirty_dot("rail-dirty-game"));
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(name)
        .aria_selected(active)
        .focusable_row(theme)
        .flex()
        .when(expanded, Styled::flex_1)
        .items_center()
        .justify_center()
        .flex_col()
        .gap(px(2.))
        .py(px(5.))
        .rounded(theme.border.radius)
        .whitespace_nowrap()
        .cursor_pointer()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if active {
            theme.colors.text
        } else {
            theme.colors.text_muted
        })
        .when(active, |segment| segment.bg(theme.colors.raised))
        .when(!active, |segment| {
            segment.hover(|style| style.text_color(theme.colors.text))
        })
        .tooltip(move |_, cx| cx.new(|_| TextTooltip(name.into())).into())
        .on_click(move |_, _, cx| {
            let _ = app.update(cx, |app, cx| {
                if !app.has_open_modal(cx) {
                    app.request_switch_game(game, cx);
                }
            });
        })
        .child(
            div()
                .relative()
                .child(logo.when(!active, |logo| logo.opacity(0.55)))
                .when(!expanded, |logo| logo.children(dot())),
        )
        .when(expanded, |segment| {
            segment.child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(theme.text.compact)
                    .child("PoE")
                    .child(
                        div()
                            .when(active, |label| label.text_color(game_color(game)))
                            .child(number),
                    )
                    .children(dot()),
            )
        })
}
