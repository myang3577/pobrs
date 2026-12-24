//! The stat list of the sidebar (upstream `RefreshStatList`): blocks of rows, the minion under
//! "Minion:" and the player under "Player:", and the breakdown of a row on hover or keyboard
//! focus. A click, Enter, or Space pins the breakdown.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Context, Div, IntoElement, MouseButton, SharedString, Window, div, prelude::*,
    px,
};
use pob_build::{SidebarBlocks, SidebarRow};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{ContextMenu, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme};

use super::SidebarPanel;
use super::skill_messages::{render_disable_reason, render_skill_messages};
use crate::header::game_metadata::game_label;
use crate::widgets::colors;
use crate::widgets::context_menu::{object_menu, stat_menu};
use crate::widgets::form::toggle_button::ToggleButton;

impl SidebarPanel {
    pub(super) fn render_stats_area(
        &self,
        game: Game,
        build: Option<&BuildView>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let empty = build.is_none_or(|b| b.sidebar.player.is_empty());
        let pinned_key = self.breakdown.pinned_key();

        let mut content = div()
            .scroll_area(
                "sidebar-stats-scroll",
                ScrollAxes::Vertical,
                &self.stats_scroll,
            )
            .scroll_keys(&self.stats_pane_focus, &self.stats_scroll)
            .flex_1()
            .min_h_0()
            .on_scroll(cx.listener(|view, _, _, cx| {
                if view.breakdown.clear_hover() {
                    cx.notify();
                }
            }))
            .px(px(12.))
            .pb(px(12.))
            .pt(px(6.))
            .flex()
            .flex_col();

        if empty {
            let msg = match build {
                None => format!("No {} build imported.", game_label(game)),
                Some(_) => "Stat calculations require game data.".to_owned(),
            };
            content = content.child(
                div()
                    .pt(px(4.))
                    .text_size(px(14.))
                    .text_color(theme.colors.text_muted)
                    .child(msg),
            );
        } else if let Some(build) = build {
            let breakdowns_enabled = build.evaluated;
            let mut row_counter = 0_usize;
            let sidebar = &build.sidebar;
            content = content.children(render_skill_messages(
                "sidebar-player-messages",
                &sidebar.player_messages,
                theme,
            ));
            if let Some(minion) = &build.sidebar.minion {
                content = content
                    .child(actor_title("Minion:", theme))
                    .children(render_skill_messages(
                        "sidebar-minion-messages",
                        &sidebar.minion_messages,
                        theme,
                    ))
                    .child(self.render_blocks(
                        minion,
                        breakdowns_enabled,
                        pinned_key,
                        &mut row_counter,
                        cx,
                    ));
            }
            if build.sidebar.minion.is_some() {
                content = content.child(actor_title("Player:", theme));
            }
            if let Some(reason) = &sidebar.disable_reason {
                content = content
                    .child(actor_title("Skill disabled:", theme))
                    .child(render_disable_reason(reason, theme));
            }
            content = content.child(self.render_blocks(
                &build.sidebar.player,
                breakdowns_enabled,
                pinned_key,
                &mut row_counter,
                cx,
            ));
        }

        div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .child(content)
            .child(
                Scrollbar::vertical("sidebar-stats-scrollbar", &self.stats_scroll)
                    .overlay()
                    .auto_hide(),
            )
    }

    fn render_blocks(
        &self,
        blocks: &SidebarBlocks,
        breakdowns_enabled: bool,
        pinned_key: Option<&str>,
        row_counter: &mut usize,
        cx: &Context<Self>,
    ) -> Div {
        let mut list = div().flex().flex_col().gap(px(6.));
        for block in blocks {
            let mut block_div = div().flex().flex_col();
            for row in block {
                let row_id = *row_counter;
                *row_counter += 1;
                block_div = block_div.child(self.render_stat_row(
                    row_id,
                    row,
                    breakdowns_enabled,
                    pinned_key,
                    cx,
                ));
            }
            list = list.child(block_div);
        }
        list
    }

    fn render_stat_row(
        &self,
        row_id: usize,
        row: &SidebarRow,
        breakdowns_enabled: bool,
        pinned_key: Option<&str>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let breakdown_key = breakdowns_enabled.then(|| row.breakdown.clone()).flatten();
        let is_pinned = breakdown_key
            .as_deref()
            .is_some_and(|key| pinned_key == Some(key));
        let label_color = colors::tone_color(row.color.as_deref(), theme.colors.text_muted);
        let value_row = render_stat_value(row, is_pinned, theme);

        let mut item = div()
            .id(SharedString::from(format!("stat-row-{row_id}")))
            .relative()
            .flex()
            .flex_col()
            .py(px(1.))
            .px(px(2.))
            .when(is_pinned, |el| el.bg(theme.colors.selection_fill))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(label_color)
                            .child(format!("{}:", row.label)),
                    )
                    .child(value_row),
            )
            .when_some(row.skill_part.as_ref(), |el, part| {
                el.child(
                    div()
                        .flex()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(theme.colors.text_muted)
                        .child(part.clone()),
                )
            })
            .when_some(row.source.as_ref(), |el, source| {
                el.child(
                    div()
                        .flex()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(colors::warn())
                        .child(format!("from {source}")),
                )
            });

        let menu_value = row.text.clone();
        let menu_key = breakdown_key.clone();
        let mut menu_bounds = None;
        if let Some(key) = breakdown_key {
            let (tracked, row_bounds) = self.stat_focus.track(&key, item, cx);
            menu_bounds = Some(Rc::clone(&row_bounds));
            let hover_bounds = Rc::clone(&row_bounds);
            let key_bounds = Rc::clone(&row_bounds);
            let (hover_key, key_key, debug_key) = (key.clone(), key.clone(), key.clone());
            item = tracked
                .debug_selector(move || format!("sidebar-stat-{debug_key}"))
                .toggle_button(is_pinned)
                .aria_label(row.label.clone())
                .cursor_pointer()
                .hover(|style| style.bg(theme.controls.button.bg.hover))
                .on_hover(cx.listener(move |view, hovered, _, cx| {
                    let corner = hover_bounds.get().top_right();
                    view.breakdown
                        .on_row_hover(hover_key.clone(), corner, *hovered, cx, |v| {
                            &mut v.breakdown
                        });
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |view, _, _, cx| {
                        cx.stop_propagation();
                        let corner = row_bounds.get().top_right();
                        view.breakdown
                            .on_row_click(key.clone(), corner, cx, |v| &mut v.breakdown);
                    }),
                )
                // The mouse pins on mouse down; Enter and Space pin here.
                .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
                    if event.is_keyboard() {
                        let corner = key_bounds.get().top_right();
                        view.breakdown
                            .on_row_click(key_key.clone(), corner, cx, |v| &mut v.breakdown);
                    }
                }));
        }

        with_stat_menu(row_id, item, menu_value, menu_key.zip(menu_bounds), cx)
    }

    /// Keeps a focus target for each row of `build` with a breakdown. The focus of a row shows its
    /// breakdown as a hover does.
    pub(super) fn sync_stat_focus(
        &mut self,
        build: Option<&BuildView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys: Vec<String> = build
            .filter(|build| build.evaluated)
            .into_iter()
            .flat_map(|build| build.sidebar.minion.iter().chain([&build.sidebar.player]))
            .flatten()
            .flatten()
            .filter_map(|row| row.breakdown.clone())
            .collect();
        self.stat_focus
            .sync(keys, window, cx, |view, key, focused, bounds, cx| {
                let corner = bounds.get().top_right();
                view.breakdown
                    .on_row_hover(key.clone(), corner, focused, cx, |v| &mut v.breakdown);
            });
    }
}

fn render_stat_value(row: &SidebarRow, is_pinned: bool, theme: &Theme) -> Div {
    let value_color = if is_pinned {
        gpui::white()
    } else if row.negative {
        colors::stat_negative()
    } else {
        colors::stat_value()
    };
    div()
        .flex()
        .items_baseline()
        .gap(px(3.))
        .font_family(theme.text.mono_family.clone())
        .text_size(px(13.))
        .text_color(value_color)
        .child(row.text.clone())
        .when_some(row.note.as_ref(), |el, note| {
            el.child(
                div()
                    .text_color(theme.colors.text_muted)
                    .child(format!("({note})")),
            )
        })
}

fn actor_title(title: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .mt(px(6.))
        .mb(px(3.))
        .text_size(px(14.))
        .text_color(theme.colors.text)
        .child(title)
}

/// `item` with the menu of the stat row `row_id`: it shows the breakdown of `breakdown`, a key and
/// the bounds of its row, and copies `value`.
fn with_stat_menu(
    row_id: usize,
    item: impl IntoElement,
    value: String,
    breakdown: Option<(String, Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>)>,
    cx: &Context<SidebarPanel>,
) -> ContextMenu {
    let view = cx.entity().downgrade();
    object_menu(("stat-menu", row_id), item, move |_, _| {
        let show = breakdown.clone().map(|(key, bounds)| {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| {
                    let corner = bounds.get().top_right();
                    view.breakdown
                        .pin(key.clone(), corner, cx, |v| &mut v.breakdown);
                });
            }
        });
        stat_menu(show, &value)
    })
}
