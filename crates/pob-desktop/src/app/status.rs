//! Status banners and data-load diagnostics for the desktop workspace area.

use gpui::{App, Div, Entity, FontWeight, Hsla, IntoElement, div, prelude::*, px};
use pob_core::Game;
use pob_workbench::settings::{DesktopStatus, RestoreError};
use rubigo::{Button, SectionHeader, Theme};

use crate::header::game_metadata::game_label;
use crate::widgets::colors;
use crate::workbench::WorkbenchStore;

/// Renders the error and notice banners above the active workspace content.
pub(super) fn render_banners(store: &Entity<WorkbenchStore>, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let (error, notice) = {
        let s = store.read(cx);
        (s.error().map(str::to_owned), s.notice().map(str::to_owned))
    };
    let mut container = div().flex().flex_col();
    if let Some(message) = error {
        let target = store.clone();
        container = container.child(render_banner(
            "dismiss-error",
            message,
            colors::danger(),
            colors::danger(),
            move |cx| target.update(cx, WorkbenchStore::clear_error),
        ));
    }
    if let Some(message) = notice {
        let target = store.clone();
        container = container.child(render_banner(
            "dismiss-notice",
            message,
            theme.colors.hairline,
            theme.colors.text_muted,
            move |cx| target.update(cx, WorkbenchStore::clear_notice),
        ));
    }
    container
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
pub(super) fn render_status_area(store: &Entity<WorkbenchStore>, cx: &App) -> impl IntoElement {
    let theme = Theme::get(cx);
    let (loading, status) = {
        let s = store.read(cx);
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
            .child(render_data_status_section(&status, theme))
            .when(!status.restore_errors.is_empty(), |el| {
                el.child(render_restore_errors(&status.restore_errors, theme))
            });
    }
    panel
}

fn render_data_status_section(status: &DesktopStatus, theme: &Theme) -> Div {
    let game_row = |game: Game, dir: Option<&str>| {
        let loaded = status.status.loaded_games.contains(&game);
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
            .when_some(dir, |row, path| {
                row.child(
                    div()
                        .font_family(theme.text.mono_family.clone())
                        .text_size(px(12.))
                        .text_color(theme.colors.text_muted)
                        .child(path.to_owned()),
                )
            })
    };

    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(SectionHeader::new("Game Data"))
        .child(game_row(Game::Poe1, status.poe1_data_dir.as_deref()))
        .child(game_row(Game::Poe2, status.poe2_data_dir.as_deref()))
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
