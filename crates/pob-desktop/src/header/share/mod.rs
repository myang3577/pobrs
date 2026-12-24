//! The share popover of the header: the build code, its link, the build file, and the build
//! planner of the game.

mod export;
pub mod planner;

use gpui::{
    AppContext, Context, Entity, IntoElement, Render, Subscription, Task, Window, div, prelude::*,
    px,
};
use pob_core::Game;
use rubigo::TextInput;

use crate::session::SessionController;
use export::ExportState;
use planner::PlannerSection;

/// The share commands of the build of a window. The code is ready when the popover opens, and
/// follows the build while it is open.
pub struct SharePanel {
    session: Entity<SessionController>,
    code_field: Entity<TextInput>,
    export: Option<ExportState>,
    /// The build revision whose export runs.
    exporting: Option<u64>,
    /// Whether the popover shows.
    is_shown: bool,
    planner: Entity<PlannerSection>,
    file_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl SharePanel {
    /// Creates the panel for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code_field = cx.new(|cx| {
            TextInput::new(window, cx)
                .aria_label("Build code")
                .read_only()
                .select_all_on_click()
        });
        let planner = cx.new(|cx| PlannerSection::new(session.clone(), window, cx));
        let subscriptions = [
            cx.observe(&session, |this, _, cx| this.follow_build(cx)),
            cx.observe(&planner, |_, _, cx| cx.notify()),
        ];
        Self {
            session,
            code_field,
            export: None,
            exporting: None,
            is_shown: false,
            planner,
            file_task: None,
            _subscriptions: subscriptions,
        }
    }

    /// The section that sends a `PoE` 2 build to the game.
    #[must_use]
    pub const fn planner(&self) -> &Entity<PlannerSection> {
        &self.planner
    }

    /// The read-only field with the code or the link.
    #[must_use]
    pub const fn code_field(&self) -> &Entity<TextInput> {
        &self.code_field
    }

    /// Shows or hides the panel. Only a shown panel keeps the code of the build.
    pub(super) fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.is_shown != shown {
            self.is_shown = shown;
            if !shown {
                self.planner.update(cx, PlannerSection::clear_status);
            }
            self.follow_build(cx);
        }
    }
}

impl Render for SharePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build();
        let is_poe2 = build.is_some_and(|build| build.game == Game::Poe2);
        div()
            .debug_selector(|| "share-panel".to_owned())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.render_code(cx))
            .when(is_poe2, |panel| panel.child(self.planner.clone()))
    }
}
