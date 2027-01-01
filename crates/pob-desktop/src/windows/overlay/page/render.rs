//! The layout of the page.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Render, Role, SharedString,
    Styled, Window, div, prelude::*, px, relative,
};
use pob_core::Game;
use pob_session::settings::overlay::{ChatGames, OverlayAction};
use rubigo::{Button, Icon, IconName, Panel, ScrollArea, ScrollAxes, Scrollbar, Theme};

use super::OverlayPage;
use super::chat_rows::ChatRow;
use super::record::KeyTarget;
use crate::widgets::colors;
use crate::widgets::form::switch::switch;
use crate::widgets::form::view_switch::view_switch;

/// The largest width of the page content.
const CONTENT_WIDTH: f32 = 1000.;
const PADDING: f32 = 24.;
const GAP: f32 = 16.;
const LEAGUE_WIDTH: f32 = 230.;

fn error_text(error: impl Into<SharedString>, cx: &gpui::App) -> Div {
    let error = error.into();
    let name = error.clone();
    div()
        .debug_selector(move || name.to_string())
        .text_color(colors::danger())
        .text_size(Theme::get(cx).text.compact)
        .child(error)
}

fn muted(text: impl Into<SharedString>, cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .text_color(theme.colors.text_muted)
        .text_size(theme.text.compact)
        .child(text.into())
}

/// A frame like a panel, without a title.
fn card(cx: &gpui::App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex_none()
        .rounded(theme.border.panel_radius)
        .border(theme.border.width)
        .border_color(theme.colors.hairline)
        .bg(theme.colors.surface)
}

impl OverlayPage {
    fn permission_card(cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        card(cx)
            .debug_selector(|| "overlay-permission".to_owned())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(14.))
            .px(theme.space.lg)
            .py(px(14.))
            .border_color(theme.colors.border_strong)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(22.))
                    .color(colors::warn()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(320.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("pobrs can't send keys to the game yet"),
                    )
                    .child(muted(
                        "macOS needs your permission once. Turn on pobrs under Accessibility.",
                        cx,
                    )),
            )
            .child(
                Button::new("overlay-page-permission", "Open System Settings")
                    .primary()
                    .on_click(|_, _, cx| super::super::ask_for_permission(cx)),
            )
    }

    fn action_button(&self, action: OverlayAction, cx: &Context<Self>) -> impl IntoElement + use<> {
        let key = self.settings.key(action);
        let name = match action {
            OverlayAction::CheckPrice => "Check price",
            OverlayAction::OpenWiki => "Open wiki",
            OverlayAction::OpenDatabase => "Open in Database",
            OverlayAction::OpenApp => "Open pobrs in game",
        };
        self.key_button(
            KeyTarget::Action(action),
            Some(key),
            format!("{name} key, {key}"),
            cx,
        )
    }

    /// The switch of the overlay, and the key that opens pobrs in game.
    fn overlay_card(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let label = "Show the overlay in game";
        let page = cx.entity();
        let row = || {
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .px(theme.space.lg)
                .font_weight(FontWeight::SEMIBOLD)
        };
        let enabled = row()
            .py(px(14.))
            .border_b(theme.border.width)
            .border_color(theme.colors.hairline)
            .child(
                div().flex_1().min_w_0().child(label).child(
                    muted("pobrs stays in the tray when you close its window.", cx)
                        .font_weight(FontWeight::NORMAL),
                ),
            )
            .child(switch(
                "overlay-enabled",
                label,
                self.settings.enabled(),
                move |enabled, window, cx| {
                    page.update(cx, |page, cx| page.set_enabled(enabled, window, cx));
                },
                cx,
            ));
        let error = self.action_error(OverlayAction::OpenApp);
        let open = row()
            .py(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child("Open pobrs in game")
                    .children(
                        error.map(|error| error_text(error, cx).font_weight(FontWeight::NORMAL)),
                    ),
            )
            .child(self.action_button(OverlayAction::OpenApp, cx));
        card(cx).flex().flex_col().child(enabled).child(open)
    }

    fn items_panel(&self, cx: &Context<Self>) -> Panel {
        let field = |label: &'static str, control: AnyElement, error: Option<String>| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(muted(label, cx))
                .child(control)
                .children(error.map(|error| error_text(error, cx).max_w(px(LEAGUE_WIDTH))))
        };
        let actions = [
            ("Check price", OverlayAction::CheckPrice),
            ("Open in Database", OverlayAction::OpenDatabase),
            ("Open wiki", OverlayAction::OpenWiki),
        ];
        // The errors are under the fields, so that they do not move them.
        let errors = actions.map(|(label, action)| {
            self.action_error(action).map(|error| {
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(6.))
                    .mt(px(6.))
                    .child(muted(label, cx))
                    .child(error_text(error, cx))
            })
        });
        let actions = actions.map(|(label, action)| {
            let button = div().flex().child(self.action_button(action, cx));
            field(label, button.into_any_element(), None)
        });
        let leagues = self.leagues.iter().map(|league| {
            let label = match league.game {
                Game::Poe1 => "PoE 1 league",
                Game::Poe2 => "PoE 2 league",
            };
            let select = div()
                .debug_selector(move || label.to_owned())
                .w(px(LEAGUE_WIDTH))
                .child(league.select.clone());
            let error = league.error.is_some();
            field(
                label,
                select.into_any_element(),
                error.then(|| "Couldn't load the leagues from the trade site.".to_owned()),
            )
        });
        Panel::new("Items")
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_x(px(24.))
                    .gap_y(px(14.))
                    .children(actions)
                    .children(leagues),
            )
            .children(errors.into_iter().flatten())
    }

    fn chat_row(&self, row: &ChatRow, cx: &Context<Self>) -> Div {
        let id = row.id;
        let key = row.key.map(|key| key.to_string());
        let text = row.text.read(cx).text().trim().to_owned();
        let label = format!(
            "Key for {}, {}",
            if text.is_empty() { "a chat key" } else { &text },
            key.as_deref().unwrap_or("not set"),
        );
        let games = ChatGames::ALL.map(|games| {
            let button = Button::new(
                SharedString::from(format!("overlay-games-{id}-{games:?}")),
                games.label(),
            )
            .on_click(cx.listener(move |page, _, window, cx| {
                page.change_row(id, |row| row.games = games, window, cx);
            }));
            (button, row.games == games)
        });
        let remove = Button::new(
            SharedString::from(format!("overlay-remove-{id}")),
            format!("Remove {}", key.as_deref().unwrap_or("the key")),
        )
        .icon_only(IconName::Trash2)
        .on_click(cx.listener(move |page, _, window, cx| page.remove_row(id, window, cx)));
        let refused = || row.key.and_then(|key| self.refused_error(key));
        let error = row.error.clone().or_else(refused);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(self.key_button(KeyTarget::Chat(id), row.key, label, cx))
                    .child(
                        div()
                            .debug_selector(move || format!("overlay-text-{id}"))
                            .flex_1()
                            .min_w_0()
                            .child(row.text.clone()),
                    )
                    .child(
                        view_switch(games, cx)
                            .id(SharedString::from(format!("overlay-games-{id}")))
                            .flex_none()
                            .role(Role::Group)
                            .aria_label("Game"),
                    )
                    .child(remove),
            )
            .children(error.map(|error| error_text(error, cx)))
    }

    fn chat_panel(&self, cx: &Context<Self>) -> Panel {
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(10.))
            .child(
                Button::new("overlay-add-key", "Add key")
                    .icon(IconName::Plus)
                    .on_click(cx.listener(|page, _, window, cx| page.add_row(window, cx))),
            )
            .child(
                Button::new("overlay-reset-keys", "Reset to defaults")
                    .icon(IconName::RotateCcw)
                    .on_click(cx.listener(|page, _, window, cx| page.reset_keys(window, cx))),
            );
        Panel::new("Chat keys").flex_none().child(
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(self.rows.iter().map(|row| self.chat_row(row, cx)))
                .child(buttons),
        )
    }
}

impl Render for OverlayPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(CONTENT_WIDTH))
            .p(px(PADDING))
            .gap(px(GAP))
            .children(self.save_error.clone().map(|error| error_text(error, cx)))
            .when(self.lacks_permission, |content| {
                content.child(Self::permission_card(cx))
            })
            .child(self.overlay_card(cx))
            .child(self.items_panel(cx))
            .child(self.chat_panel(cx))
            .child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_dim)
                    .child(
                        "This product isn't affiliated with or endorsed by Grinding Gear Games \
                         in any way.",
                    ),
            );
        div()
            .id("overlay-page")
            .debug_selector(|| "overlay-page".to_owned())
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .text_color(theme.colors.text)
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(
                div()
                    .scroll_area("overlay-page-scroll", ScrollAxes::Vertical, &self.scroll)
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(content),
            )
            .child(
                Scrollbar::vertical("overlay-page-scrollbar", &self.scroll)
                    .overlay()
                    .auto_hide(),
            )
    }
}
