//! Left sidebar panel: tab navigation, main skill selectors, scrolling stats with breakdown
//! popover, build warnings, and About footer.

mod breakdown_popover;
pub mod group_tooltip;
pub(crate) mod main_skill;
mod warnings;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Context, Div, Entity, EventEmitter, IntoElement, MouseButton, Render, ScrollHandle,
    SharedString, Subscription, Window, canvas, div, prelude::*, px, relative,
};
use pob_app::{MonsterLibrary, SidebarBlocks, SidebarRow};
use pob_core::Game;
use pob_workbench::BuildView;
use rubigo::{Button, Scrollbar, Tab, Tabs, Theme};

use breakdown_popover::SidebarBreakdownState;
use main_skill::{MainSkillControls, MainSkillNames, MainSkillTarget};
use warnings::render_warnings;

use crate::header::game_metadata::game_label;
use crate::tabs::TabId;
use crate::widgets::colors;
use crate::workbench::WorkbenchStore;

/// Fixed width of the left sidebar, matching upstream `Build.lua`.
pub const SIDEBAR_WIDTH_PX: f32 = 300.0;

/// Events emitted by [`SidebarView`] to the root shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarEvent {
    /// User clicked a tab button in the sidebar strip.
    SelectTab(TabId),
    /// User clicked the About button in the sidebar footer.
    ToggleAbout,
    /// User clicked `Manage Spectres...` or `Manage Beasts...` in main skill choices.
    OpenMonsterLibrary(MonsterLibrary),
}

/// Left panel of the desktop workbench.
pub struct SidebarView {
    store: Entity<WorkbenchStore>,
    active_tab: Option<TabId>,
    main_skill: MainSkillControls,
    breakdown: SidebarBreakdownState,
    stats_scroll: ScrollHandle,
    warnings_open: bool,
    _subscription: Subscription,
}

impl EventEmitter<SidebarEvent> for SidebarView {}

impl SidebarView {
    /// Creates the sidebar bound to `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let main_skill = MainSkillControls::new(
            MainSkillTarget::Active(store.clone()),
            MainSkillNames::SIDEBAR,
            window,
            cx,
            |view| &mut view.main_skill,
        );
        let breakdown = SidebarBreakdownState::new(store.clone());
        let subscription = cx.observe(&store, |this, _, cx| this.sync_from_store(cx));
        let mut view = Self {
            store,
            active_tab: None,
            main_skill,
            breakdown,
            stats_scroll: ScrollHandle::new(),
            warnings_open: false,
            _subscription: subscription,
        };
        view.sync_from_store(cx);
        view
    }

    /// Updates which tab appears selected in the sidebar strip.
    pub fn set_active_tab(&mut self, tab: Option<TabId>, cx: &mut Context<Self>) {
        if self.active_tab != tab {
            self.active_tab = tab;
            cx.notify();
        }
    }

    /// Unpins any open stat breakdown popover (for example on Escape).
    pub fn dismiss_popover(&mut self, cx: &mut Context<Self>) -> bool {
        if self.breakdown.unpin() {
            cx.notify();
            true
        } else {
            false
        }
    }

    /// Whether a sidebar stat breakdown is currently pinned open.
    #[must_use]
    pub fn has_pinned_breakdown(&self) -> bool {
        self.breakdown.is_pinned()
    }

    /// Breakdown key of the currently pinned sidebar stat row, if any.
    #[must_use]
    pub fn pinned_breakdown_key(&self) -> Option<&str> {
        self.breakdown.pinned_key()
    }

    /// Whether a non-empty breakdown for `key` is loaded in the current build revision cache.
    #[must_use]
    pub fn has_loaded_breakdown(&self, key: &str) -> bool {
        self.breakdown.has_loaded(key)
    }

    fn sync_from_store(&mut self, cx: &mut Context<Self>) {
        let (build, revision, generation) = {
            let store = self.store.read(cx);
            (
                store.build().cloned(),
                store.build_revision(),
                store.build_generation(),
            )
        };
        self.breakdown
            .sync_revision(revision, generation, build.as_ref(), cx, |v| {
                &mut v.breakdown
            });
        self.main_skill.sync(build.as_ref(), revision, cx);
        cx.notify();
    }

    fn render_tab_strip(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let rows = TabId::rows();
        if rows.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(rows.iter().enumerate().map(|(row_idx, row)| {
                    Tabs::new(("sidebar-tabs", row_idx)).w_full().children(
                        row.iter().enumerate().map(|(col_idx, &tab)| {
                            Tab::new(("sidebar-tab", row_idx * 10 + col_idx), tab.label())
                                .flex_1()
                                .text_size(px(12.))
                                .selected(self.active_tab == Some(tab))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(SidebarEvent::SelectTab(tab));
                                }))
                        }),
                    )
                })),
        )
    }

    fn render_stats_area(&self, game: Game, build: Option<&BuildView>, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let empty = build.is_none_or(|b| b.sidebar.player.is_empty());
        let pinned_key = self.breakdown.pinned_key();

        let mut content = div()
            .id("sidebar-stats-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.stats_scroll)
            .px(px(12.))
            .pb(px(12.))
            .pt(px(6.))
            .flex()
            .flex_col();

        if empty {
            let msg = match build {
                None => format!("No {} build imported.", game_label(game)),
                Some(_) => "Load game data for this game to calculate stats.".to_owned(),
            };
            content = content.child(
                div()
                    .pt(px(4.))
                    .text_size(px(13.))
                    .text_color(theme.colors.text_muted)
                    .child(msg),
            );
        } else if let Some(build) = build {
            let breakdowns_enabled = build.evaluated;
            let mut row_counter = 0_usize;
            if let Some(minion) = &build.sidebar.minion {
                content = content
                    .child(actor_title("Minion:", theme))
                    .child(Self::render_blocks(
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
            if build.sidebar.skill_disabled {
                content = content.child(actor_title("Skill disabled:", theme));
            }
            content = content.child(Self::render_blocks(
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
                block_div = block_div.child(Self::render_stat_row(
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
                            .text_size(px(12.5))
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
                        .text_size(px(11.5))
                        .text_color(theme.colors.text_muted)
                        .child(part.clone()),
                )
            })
            .when_some(row.source.as_ref(), |el, source| {
                el.child(
                    div()
                        .flex()
                        .justify_center()
                        .text_size(px(11.5))
                        .text_color(colors::warn())
                        .child(format!("from {source}")),
                )
            });

        if let Some(key) = breakdown_key {
            let row_bounds = Rc::new(Cell::new(Bounds::default()));
            let probe_bounds = Rc::clone(&row_bounds);
            let hover_bounds = Rc::clone(&row_bounds);
            let click_bounds = row_bounds;
            let hover_key = key.clone();
            let debug_key = key.clone();
            item = item
                .debug_selector(move || format!("sidebar-stat-{debug_key}"))
                .cursor_pointer()
                .hover(|style| style.bg(theme.controls.button.bg.hover))
                .child(
                    canvas(
                        move |bounds, _, _| probe_bounds.set(bounds),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .on_hover(cx.listener(move |view, hovered, _, cx| {
                    let top = hover_bounds.get().top();
                    view.breakdown
                        .on_row_hover(hover_key.clone(), top, *hovered, cx, |v| &mut v.breakdown);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |view, _, _, cx| {
                        cx.stop_propagation();
                        let top = click_bounds.get().top();
                        view.breakdown
                            .on_row_click(key.clone(), top, cx, |v| &mut v.breakdown);
                    }),
                );
        }

        item
    }

    fn render_footer(app_version: Option<&str>, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(5.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .text_size(px(12.))
            .child(
                Button::new("sidebar-about", "About")
                    .compact()
                    .tooltip("About and keyboard shortcuts (F1)")
                    .text_size(px(12.))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SidebarEvent::ToggleAbout))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .line_height(relative(1.25))
                    .child(div().text_color(theme.colors.text).child("pobrs"))
                    .when_some(app_version, |col, version| {
                        col.child(
                            div()
                                .text_color(theme.colors.text_muted)
                                .child(format!("Version: {version}")),
                        )
                    }),
            )
    }
}

impl Render for SidebarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let (game, app_version, build) = {
            let store = self.store.read(cx);
            (
                store.active_game(),
                store.status().map(|s| s.app_version.clone()),
                store.build().cloned(),
            )
        };
        let warnings_list = build
            .as_ref()
            .map_or(&[][..], |b| b.sidebar.warnings.as_slice());

        let tab_strip = self.render_tab_strip(cx);
        let has_nav = tab_strip.is_some() || build.is_some();

        let popover = self
            .breakdown
            .render_popover(window.viewport_size(), cx, |v| &mut v.breakdown);

        div()
            .relative()
            .flex()
            .flex_none()
            .flex_col()
            .w(px(SIDEBAR_WIDTH_PX))
            .h_full()
            .min_h_0()
            .bg(theme.colors.surface)
            .border_r_1()
            .border_color(theme.colors.hairline)
            .font_family(theme.text.family.clone())
            .text_color(theme.colors.text)
            .when(has_nav, |sidebar| {
                sidebar.child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(8.))
                        .border_b_1()
                        .border_color(theme.colors.hairline)
                        .when_some(tab_strip, ParentElement::child)
                        .when_some(build.as_ref(), |nav, build| {
                            nav.child(self.main_skill.render(
                                build,
                                cx,
                                |v| &mut v.main_skill,
                                |library, cx| cx.emit(SidebarEvent::OpenMonsterLibrary(library)),
                            ))
                        }),
                )
            })
            .child(self.render_stats_area(game, build.as_ref(), cx))
            .when_some(
                render_warnings(
                    warnings_list,
                    self.warnings_open,
                    cx.listener(|view, hovered, _, cx| {
                        view.warnings_open = *hovered;
                        cx.notify();
                    }),
                    cx,
                ),
                |sidebar, warnings_el| sidebar.child(warnings_el),
            )
            .child(Self::render_footer(app_version.as_deref(), cx))
            .when_some(popover, ParentElement::child)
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
        .text_size(px(12.))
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
        .text_size(px(13.))
        .text_color(theme.colors.text)
        .child(title)
}
