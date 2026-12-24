//! The game rail: `PoE` 1 and `PoE` 2, and the app buttons at the bottom.

use gpui::{App, FontWeight, Hsla, IntoElement, Role, WeakEntity, div, prelude::*, px, rgb};
use pob_core::Game;
use rubigo::{Button, FocusableRow, IconName, TextTooltip, Theme};

use super::update_button::UpdateButton;
use super::{GAME_RAIL_WIDTH_PX, dirty_dot};
use crate::app::DesktopApp;
use crate::header::game_metadata::{GAMES, game_name};

/// What the game rail shows.
pub(in crate::app) struct GameRailState<'a> {
    /// The game of the window.
    pub active: Game,
    /// Whether each game of [`GAMES`] has a document with unsaved changes.
    pub dirty: [bool; GAMES.len()],
    /// The update that waits for the user.
    pub update: Option<&'a UpdateButton>,
}

/// Renders the game rail. A click on the other game switches to it.
pub(in crate::app) fn render_game_rail(
    state: &GameRailState<'_>,
    app: &WeakEntity<DesktopApp>,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "game-rail".to_owned())
        .flex()
        .flex_none()
        .flex_col()
        .w(px(GAME_RAIL_WIDTH_PX))
        .pl(px(6.))
        .py(px(8.))
        .gap(px(6.))
        .bg(theme.colors.background.blend(gpui::black().opacity(0.4)))
        .children(
            GAMES
                .into_iter()
                .zip(state.dirty)
                .map(|(game, dirty)| render_game(game, game == state.active, dirty, app, theme)),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .pr(px(6.))
                .children(state.update.map(UpdateButton::render))
                .child(
                    Button::new("rail-about", "About pobrs")
                        .icon_only(IconName::Info)
                        .on_click({
                            let app = app.clone();
                            move |_, _, cx| {
                                let _ = app.update(cx, DesktopApp::toggle_about);
                            }
                        }),
                ),
        )
}

/// The color of `game` on the rail.
fn game_color(game: Game) -> Hsla {
    rgb(match game {
        Game::Poe1 => 0x00e3_b567,
        Game::Poe2 => 0x0074_bfe0,
    })
    .into()
}

/// The element ID and the number of `game` on the rail.
const fn tile(game: Game) -> (&'static str, &'static str) {
    match game {
        Game::Poe1 => ("rail-game-poe1", "1"),
        Game::Poe2 => ("rail-game-poe2", "2"),
    }
}

fn render_game(
    game: Game,
    active: bool,
    dirty: bool,
    app: &WeakEntity<DesktopApp>,
    theme: &Theme,
) -> impl IntoElement {
    let (id, number) = tile(game);
    let name = game_name(game);
    let app = app.clone();
    let radius = theme.border.panel_radius;
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(name)
        .aria_selected(active)
        .focusable_row(theme)
        .flex()
        .flex_col()
        .items_center()
        .pt(px(8.))
        .pb(px(6.))
        .rounded_tl(radius)
        .rounded_bl(radius)
        .cursor_pointer()
        .text_color(if active {
            theme.colors.text
        } else {
            theme.colors.text_muted
        })
        .when(active, |tile| tile.bg(theme.colors.surface))
        .when(!active, |tile| {
            tile.hover(|style| style.text_color(theme.colors.text))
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
                .text_size(px(13.))
                .line_height(px(15.))
                .child("PoE")
                .when(dirty, |label| label.child(dirty_dot("rail-dirty-game"))),
        )
        .child(
            div()
                .font_family(theme.text.heading_family.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(28.))
                .line_height(px(30.))
                .when(active, |label| label.text_color(game_color(game)))
                .child(number),
        )
}
