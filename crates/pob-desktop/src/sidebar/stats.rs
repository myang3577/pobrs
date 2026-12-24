//! The rows of the stats list (upstream `RefreshStatList`) by subject, the minion under "Minion"
//! and the player under "Player". A row shows its change since the pin, and its breakdown on hover
//! or keyboard focus. A click, Enter, or Space pins the breakdown.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Context, Div, FontWeight, IntoElement, MouseButton, MouseDownEvent,
    SharedString, Window, div, prelude::*, px,
};
use pob_build::{SidebarBlocks, SidebarRow};
use pob_core::Game;
use pob_session::BuildView;
use rubigo::{
    ContextMenu, Icon, IconName, MenuItem, ScrollArea, ScrollAxes, ScrollKeys, Scrollbar, Theme,
};

use super::SidebarPanel;
use super::baseline::{Split, StatBaseline};
use super::groups::{StatGroup, group_rows};
use super::skill_messages::{render_disable_reason, render_skill_messages};
use crate::header::game_metadata::game_label;
use crate::widgets::colors;
use crate::widgets::context_menu::{object_menu, stat_menu};
use crate::widgets::form::toggle_button::ToggleButton;

/// The space at the left and the right of a row.
const ROW_INSET_PX: f32 = 14.;
/// The text size of the main stat of a group.
const MAIN_VALUE_PX: f32 = 20.;

impl SidebarPanel {
    pub(super) fn render_stats_area(
        &self,
        game: Game,
        build: Option<&BuildView>,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let empty = build.is_none_or(|b| b.sidebar.player.is_empty());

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
            .pb(px(12.))
            .flex()
            .flex_col();

        if empty {
            let msg = match build {
                None => format!("No {} build imported.", game_label(game)),
                Some(_) => "Stat calculations require game data.".to_owned(),
            };
            content = content.child(
                div()
                    .px(px(ROW_INSET_PX))
                    .pt(px(8.))
                    .text_size(theme.text.compact)
                    .text_color(theme.colors.text_muted)
                    .child(msg),
            );
        } else if let Some(build) = build {
            let pinned_sidebar = self.baseline.as_ref().map(|baseline| &baseline.sidebar);
            let mut row_counter = 0_usize;
            let sidebar = &build.sidebar;
            content = content.children(render_skill_messages(
                "sidebar-player-messages",
                &sidebar.player_messages,
                theme,
            ));
            // The pinned minion stays when the build has none now, so its lost stats show.
            let pinned_minion = pinned_sidebar.and_then(|pinned| pinned.minion.as_ref());
            if sidebar.minion.is_some() || pinned_minion.is_some() {
                let no_minion = SidebarBlocks::new();
                content = content
                    .child(actor_title("Minion", theme))
                    .children(render_skill_messages(
                        "sidebar-minion-messages",
                        &sidebar.minion_messages,
                        theme,
                    ))
                    .child(self.render_groups(
                        sidebar.minion.as_ref().unwrap_or(&no_minion),
                        build,
                        pinned_minion,
                        &mut row_counter,
                        cx,
                    ))
                    .child(actor_title("Player", theme));
            }
            if let Some(reason) = &sidebar.disable_reason {
                content = content
                    .child(actor_title("Skill disabled", theme))
                    .child(render_disable_reason(reason, theme));
            }
            content = content.child(self.render_groups(
                &sidebar.player,
                build,
                pinned_sidebar.map(|pinned| &pinned.player),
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

    /// The rows of an actor by group, with the changes from the pinned rows.
    fn render_groups(
        &self,
        blocks: &SidebarBlocks,
        build: &BuildView,
        pinned: Option<&SidebarBlocks>,
        row_counter: &mut usize,
        cx: &Context<Self>,
    ) -> Div {
        let theme = Theme::get(cx);
        let none = SidebarBlocks::new();
        let baseline = self.baseline.as_ref();
        let groups = group_rows(blocks, pinned.unwrap_or(&none), |row| {
            baseline.is_some_and(|baseline| baseline.is_lost(row, &build.stats))
        });
        let mut row_id = || {
            *row_counter += 1;
            *row_counter - 1
        };
        div().flex().flex_col().children(groups.iter().map(|rows| {
            let main = rows
                .main
                .map(|row| self.render_stat_row(row_id(), row, build, true, cx));
            let others: Vec<_> = rows
                .rows
                .iter()
                .map(|row| self.render_stat_row(row_id(), row, build, false, cx))
                .collect();
            let lost = rows
                .lost
                .iter()
                .map(|row| render_lost_row(row, baseline, build, theme));
            div()
                .flex()
                .flex_col()
                .child(group_title(rows.group, theme))
                .children(main)
                .children(others)
                .children(lost)
        }))
    }

    fn render_stat_row(
        &self,
        row_id: usize,
        row: &SidebarRow,
        build: &BuildView,
        is_main: bool,
        cx: &Context<Self>,
    ) -> ContextMenu {
        let theme = Theme::get(cx);
        let breakdown_key = build.evaluated.then(|| row.breakdown.clone()).flatten();
        let is_pinned = breakdown_key
            .as_deref()
            .is_some_and(|key| self.breakdown.pinned_key() == Some(key));
        let split = self
            .baseline
            .as_ref()
            .and_then(|baseline| baseline.split(row, &build.stats));

        let mut item = stat_row(row, split.as_ref(), is_main, theme)
            .id(SharedString::from(format!("stat-row-{row_id}")))
            .relative()
            .when(is_pinned, |el| el.bg(theme.colors.raised))
            .children(row.skill_part.as_ref().map(|part| {
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(part.clone())
            }))
            .children(row.source.as_ref().map(|source| {
                div()
                    .text_size(theme.text.small)
                    .text_color(colors::warn())
                    .child(format!("from {source}"))
            }));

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
                    cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if event.modifiers.secondary(cx) {
                            view.show_in_calcs(key.clone(), cx);
                            return;
                        }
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

/// The label, the change, and the value of a stat in one line. The color of the row tells a gain
/// from a loss.
fn stat_row(row: &SidebarRow, split: Option<&Split>, is_main: bool, theme: &Theme) -> Div {
    let split_color = |split: &Split| {
        if split.improved {
            colors::ok()
        } else {
            colors::danger()
        }
    };
    let value_color = if row.negative {
        colors::stat_negative()
    } else {
        colors::stat_value()
    };
    let value = div()
        .flex()
        .flex_none()
        .items_baseline()
        .gap(px(3.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(value_color)
        .when(is_main, |value| {
            value
                .font_family(theme.text.heading_family.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(MAIN_VALUE_PX))
        })
        .child(row.text.clone())
        .children(row.note.as_ref().map(|note| {
            div()
                .text_size(theme.text.small)
                .text_color(theme.colors.text_muted)
                .child(format!("({note})"))
        }));
    div()
        .flex()
        .flex_col()
        .px(px(ROW_INSET_PX))
        .py(px(if is_main { 4. } else { 2. }))
        .text_size(theme.text.compact)
        .when_some(split, |el, split| el.bg(split_color(split).opacity(0.15)))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(colors::tone_color(
                            row.color.as_deref(),
                            theme.colors.text_muted,
                        ))
                        .child(row.label.clone()),
                )
                .children(split.map(|split| {
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(theme.text.small)
                        .text_color(split_color(split))
                        .child(split.text.clone())
                }))
                .child(value),
        )
}

/// A stat that the build had at the pin and has no more.
fn render_lost_row(
    row: &SidebarRow,
    baseline: Option<&StatBaseline>,
    build: &BuildView,
    theme: &Theme,
) -> Div {
    let split = baseline.and_then(|baseline| baseline.split(row, &build.stats));
    let lost = SidebarRow {
        text: "0".to_owned(),
        note: None,
        negative: false,
        ..row.clone()
    };
    let key = row.key.clone();
    stat_row(&lost, split.as_ref(), false, theme)
        .debug_selector(move || format!("sidebar-lost-{key}"))
}

fn group_title(group: StatGroup, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(ROW_INSET_PX))
        .pt(px(10.))
        .pb(px(3.))
        .font_family(theme.text.heading_family.clone())
        .font_weight(theme.text.section_weight)
        .text_size(theme.text.compact)
        .text_color(theme.colors.text)
        .child(Icon::new(group.icon()).color(theme.colors.text))
        .child(group.label())
}

fn actor_title(title: &'static str, theme: &Theme) -> Div {
    div()
        .px(px(ROW_INSET_PX))
        .pt(px(10.))
        .font_family(theme.text.heading_family.clone())
        .font_weight(theme.text.section_weight)
        .text_size(theme.text.heading)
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
        let open_view = view.clone();
        let open = breakdown.clone().map(|(key, _)| {
            MenuItem::action("Open in Calcs", move |_, cx| {
                let _ = open_view.update(cx, |view, cx| view.show_in_calcs(key.clone(), cx));
            })
            .icon(IconName::Calculator)
        });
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
        let mut items = stat_menu(show, &value);
        items.splice(0..0, open);
        items
    })
}
