//! Status banners, the agent status line, and data-load diagnostics for the desktop workspace
//! area.

use gpui::{AnyElement, App, Div, Entity, FontWeight, Hsla, IntoElement, div, prelude::*, px};
use pob_core::Game;
use pob_session::settings::{DesktopStatus, RestoreError};
use rubigo::{Button, SectionHeader, Theme};

use crate::header::game_metadata::game_label;
use crate::session::SessionController;
use crate::widgets::colors;

/// Renders the error and notice banners above the active workspace content.
pub(super) fn render_banners(session: &Entity<SessionController>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let (error, notice) = {
        let s = session.read(cx);
        (s.error().map(str::to_owned), s.notice().map(str::to_owned))
    };
    let mut container = div().flex().flex_col();
    if let Some(message) = error {
        let target = session.clone();
        container = container.child(render_banner(
            "dismiss-error",
            message,
            colors::danger(),
            colors::danger(),
            move |cx| target.update(cx, SessionController::clear_error),
        ));
    }
    if let Some(message) = notice {
        let target = session.clone();
        container = container.child(render_banner(
            "dismiss-notice",
            message,
            theme.colors.hairline,
            theme.colors.text_muted,
            move |cx| target.update(cx, SessionController::clear_notice),
        ));
    }
    container
}

/// Renders the status line of the last agent change at the bottom left of the workspace area,
/// until the next change. It covers the workspace, so the view does not move.
pub(super) fn render_agent_activity(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<AnyElement> {
    let label = session.read(cx).agent_activity()?;
    let theme = Theme::get(cx);
    Some(
        div()
            .id("agent-activity")
            .debug_selector(|| "agent-activity".to_owned())
            .absolute()
            .left(px(12.))
            .bottom(px(12.))
            .max_w(px(480.))
            .px(px(8.))
            .py(px(3.))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.hairline)
            .text_color(theme.colors.text_muted)
            .text_size(px(11.))
            .truncate()
            .child(format!("Agent: {label}"))
            .into_any_element(),
    )
}

fn render_banner(
    button_id: &'static str,
    message: String,
    border_color: Hsla,
    text_color: Hsla,
    on_dismiss: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(border_color)
        .text_size(px(13.))
        .text_color(text_color)
        .child(div().flex_1().child(message))
        .child(
            Button::new(button_id, "Dismiss")
                .compact()
                .on_click(move |_, _, cx| on_dismiss(cx)),
        )
}

/// Renders game data load status and startup restore errors when no workspace tab is active.
pub(super) fn render_status_area(
    session: &Entity<SessionController>,
    cx: &App,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let (loading, status) = {
        let s = session.read(cx);
        (s.is_loading_startup(), s.status().cloned())
    };

    let mut panel = div()
        .id("workspace-status-panel")
        .flex()
        .flex_1()
        .flex_col()
        .gap(px(12.))
        .p(px(16.))
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .font_family(theme.text.family.clone())
        .text_size(theme.text.size)
        .text_color(theme.colors.text);

    if loading && status.is_none() {
        return panel.child(
            div()
                .text_color(theme.colors.text_muted)
                .child("Loading game data..."),
        );
    }

    if let Some(status) = status {
        panel = panel
            .child(render_data_status_section(&status))
            .when(!status.restore_errors.is_empty(), |el| {
                el.child(render_restore_errors(&status.restore_errors, theme))
            });
    }
    panel
}

fn render_data_status_section(status: &DesktopStatus) -> Div {
    let game_row = |game: Game| {
        let loaded = status.session_status.loaded_games.contains(&game);
        let state_label = if loaded { "Loaded" } else { "Not Loaded" };
        let state_color = if loaded { colors::ok() } else { colors::warn() };
        div()
            .flex()
            .items_baseline()
            .gap(px(10.))
            .text_size(px(13.))
            .child(
                div()
                    .w(px(56.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(game_label(game)),
            )
            .child(div().w(px(90.)).text_color(state_color).child(state_label))
    };

    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(SectionHeader::new("Game Data"))
        .child(game_row(Game::Poe1))
        .child(game_row(Game::Poe2))
}

fn render_restore_errors(errors: &[RestoreError], theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(SectionHeader::new("Data Load Errors"))
        .children(errors.iter().map(|err| {
            let heading = match &err.dir {
                Some(dir) => format!("{} ({dir})", game_label(err.game)),
                None => game_label(err.game).to_owned(),
            };
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p(px(8.))
                .border_1()
                .border_color(colors::danger())
                .text_size(px(12.5))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors::danger())
                        .child(heading),
                )
                .child(
                    div()
                        .text_color(theme.colors.text)
                        .child(err.message.clone()),
                )
        }))
}
