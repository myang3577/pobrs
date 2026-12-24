//! The stats list at the left of the build pages: main skill selectors, scrolling stats with
//! breakdown popover, and build warnings.

mod breakdown_popover;
pub mod group_tooltip;
pub(crate) mod main_skill;
mod skill_messages;
mod stats;
#[cfg(test)]
mod tests;
mod warnings;

use gpui::{
    Context, Entity, EventEmitter, FocusHandle, IntoElement, Render, ScrollHandle, Subscription,
    Window, div, prelude::*, px,
};
use pob_build::MonsterLibrary;
use rubigo::Theme;

use breakdown_popover::SidebarBreakdownState;
use main_skill::{MainSkillControls, MainSkillNames, MainSkillTarget};
use warnings::render_warnings;

use crate::session::SessionController;
use crate::widgets::input::focus_within::{FocusTargets, FocusWithin};

/// Fixed width of the stats list.
pub const SIDEBAR_WIDTH_PX: f32 = 284.0;

/// Events emitted by [`SidebarPanel`] to the root shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarEvent {
    /// User clicked `Manage Spectres...` or `Manage Beasts...` in main skill choices.
    OpenMonsterLibrary(MonsterLibrary),
}

/// Left panel of the desktop window.
pub struct SidebarPanel {
    session: Entity<SessionController>,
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
    _subscriptions: [Subscription; 2],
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
            cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() && this.breakdown.clear_hover() {
                    cx.notify();
                }
            }),
        ];
        let mut view = Self {
            session,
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
            _subscriptions: subscriptions,
        };
        view.sync_from_session(cx);
        view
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
}

impl Render for SidebarPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = self.session.read(cx);
        let (game, build) = (session.active_game(), session.build().cloned());
        let warnings_list = build
            .as_ref()
            .map_or(&[][..], |b| b.sidebar.warnings.as_slice());

        self.sync_stat_focus(build.as_ref(), window, cx);
        let theme = Theme::get(cx);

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
            .when_some(build.as_ref(), |sidebar, build| {
                sidebar.child(
                    div()
                        .flex()
                        .flex_none()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(8.))
                        .border_b_1()
                        .border_color(theme.colors.hairline)
                        .child(self.main_skill.render(
                            build,
                            cx,
                            |v| &mut v.main_skill,
                            |library, cx| cx.emit(SidebarEvent::OpenMonsterLibrary(library)),
                        )),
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
            .when_some(popover, ParentElement::child)
    }
}
