//! Left sidebar panel: tab navigation, main skill selectors, scrolling stats with breakdown
//! popover, build warnings, and the footer with About and the update button.

mod breakdown_popover;
pub mod group_tooltip;
pub(crate) mod main_skill;
mod skill_messages;
mod stats;
#[cfg(test)]
mod tests;
mod update_button;
mod warnings;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, IntoElement, Render, ScrollHandle, Subscription,
    Window, div, prelude::*, px, relative,
};
use pob_build::MonsterLibrary;
use rubigo::{Button, Tab, Tabs, Theme};

use breakdown_popover::SidebarBreakdownState;
use main_skill::{MainSkillControls, MainSkillNames, MainSkillTarget};
use update_button::UpdateButton;
use warnings::render_warnings;

use crate::session::SessionController;
use crate::tabs::TabId;
use crate::widgets::input::focus_within::{FocusTargets, FocusWithin};
use crate::windows::updates::AppUpdates;

/// Fixed width of the left sidebar, matching upstream `Build.lua`.
pub const SIDEBAR_WIDTH_PX: f32 = 300.0;

/// Events emitted by [`SidebarPanel`] to the root shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarEvent {
    /// User clicked a tab button in the sidebar strip.
    SelectTab(TabId),
    /// User clicked the About button in the sidebar footer.
    ToggleAbout,
    /// User clicked `Manage Spectres...` or `Manage Beasts...` in main skill choices.
    OpenMonsterLibrary(MonsterLibrary),
}

/// Left panel of the desktop window.
pub struct SidebarPanel {
    session: Entity<SessionController>,
    active_tab: Option<TabId>,
    main_skill: MainSkillControls,
    breakdown: SidebarBreakdownState,
    stats_scroll: ScrollHandle,
    /// The keyboard focus of the stat list, whose page keys scroll it.
    stats_pane_focus: FocusHandle,
    /// The stat rows with a breakdown, whose keyboard focus shows it, by breakdown key.
    stat_focus: FocusTargets<String>,
    warnings_open: bool,
    /// The keyboard focus of the warnings line, which shows the warnings as a hover does.
    warnings_focus: FocusWithin,
    /// The update button of the footer.
    update_button: Option<UpdateButton>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<SidebarEvent> for SidebarPanel {}

impl SidebarPanel {
    /// Creates the sidebar bound to `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let main_skill = MainSkillControls::new(
            MainSkillTarget::Active(session.clone()),
            MainSkillNames::SIDEBAR,
            window,
            cx,
            |view| &mut view.main_skill,
        );
        let breakdown = SidebarBreakdownState::new(session.clone(), cx);
        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.sync_from_session(cx)),
            // A download changes the updates many times; the footer changes only with its button.
            cx.observe_global::<AppUpdates>(|this: &mut Self, cx| {
                let button = UpdateButton::current(cx);
                if button != this.update_button {
                    this.update_button = button;
                    cx.notify();
                }
            }),
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() && this.breakdown.clear_hover() {
                    cx.notify();
                }
            }),
        ];
        let mut view = Self {
            session,
            active_tab: None,
            main_skill,
            breakdown,
            stats_scroll: ScrollHandle::new(),
            stats_pane_focus: cx.focus_handle(),
            stat_focus: FocusTargets::default(),
            warnings_open: false,
            warnings_focus: FocusWithin::new(window, cx, |view: &mut Self, focused, cx| {
                view.warnings_open = focused;
                cx.notify();
            })
            .tab_stop(true),
            update_button: UpdateButton::current(cx),
            _subscriptions: subscriptions,
        };
        view.sync_from_session(cx);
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

    fn sync_from_session(&mut self, cx: &mut Context<Self>) {
        let (build, revision, generation) = {
            let session = self.session.read(cx);
            (
                session.build().cloned(),
                session.build_revision(),
                session.build_generation(),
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
                                .flex_auto()
                                .px(px(2.))
                                .text_size(px(12.5))
                                .selected(self.active_tab == Some(tab))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(SidebarEvent::SelectTab(tab));
                                }))
                        }),
                    )
                })),
        )
    }

    fn render_footer(&self, app_version: Option<&str>, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let update_button = self.update_button.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(5.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .text_size(px(13.))
            .child(
                Button::new("sidebar-about", "About")
                    .compact()
                    .tooltip("About pobrs")
                    .text_size(px(13.))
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
            .when_some(update_button, |footer, button| {
                footer.child(div().flex_1()).child(button.render())
            })
    }
}

impl Render for SidebarPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (game, app_version, build) = {
            let session = self.session.read(cx);
            (
                session.active_game(),
                session.status().map(|s| s.app_version.clone()),
                session.build().cloned(),
            )
        };
        let warnings_list = build
            .as_ref()
            .map_or(&[][..], |b| b.sidebar.warnings.as_slice());

        self.sync_stat_focus(build.as_ref(), window, cx);
        let theme = Theme::get(cx);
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
                    &self.warnings_focus.handle,
                    cx.listener(|view, hovered, _, cx| {
                        view.warnings_open = *hovered;
                        cx.notify();
                    }),
                    cx,
                ),
                |sidebar, warnings_el| sidebar.child(warnings_el),
            )
            .child(self.render_footer(app_version.as_deref(), cx))
            .when_some(popover, ParentElement::child)
    }
}
