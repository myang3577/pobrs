//! The share popover of the header: the build code, its link, and the files of the build.

mod export;
pub mod planner;

use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, IntoElement, Render,
    Subscription, Task, WeakEntity, Window, div, prelude::*, px,
};
use pob_core::Game;
use rubigo::{Button, IconName, Modal, TextInput, Theme};

use crate::session::SessionController;
use crate::widgets::form::muted;
use export::ExportState;
use planner::PlannerSection;

/// Width of the dialog of the planner files.
const PLANNER_WIDTH_PX: f32 = 640.;

/// Events of the [`SharePanel`] for the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharePanelEvent {
    /// The dialog of the planner files opened, which takes the place of the popover.
    PlannerOpened,
}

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
    is_planner_open: bool,
    file_task: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<SharePanelEvent> for SharePanel {}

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
            is_planner_open: false,
            file_task: None,
            _subscriptions: subscriptions,
        }
    }

    /// The planner files of `PoE` 2 builds.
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
            self.follow_build(cx);
        }
    }

    /// Whether a dialog of the panel is open.
    #[must_use]
    pub fn has_dialog(&self, cx: &App) -> bool {
        self.is_planner_open || self.planner.read(cx).message_text().is_some()
    }

    /// Opens or closes the dialog of the planner files.
    pub fn set_planner_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.is_planner_open = open;
        if open {
            cx.emit(SharePanelEvent::PlannerOpened);
        }
        cx.notify();
    }

    /// The dialogs of the panel, which the shell draws over the whole window.
    pub fn dialogs(&self, this: &WeakEntity<Self>, cx: &App) -> Vec<AnyElement> {
        let mut dialogs = Vec::new();
        if self.is_planner_open {
            let close = this.clone();
            dialogs.push(
                Modal::new("planner", "Planner files")
                    .w(px(PLANNER_WIDTH_PX))
                    .on_close(move |_, cx| {
                        let _ = close.update(cx, |this, cx| this.set_planner_open(false, cx));
                    })
                    .child(self.planner.clone())
                    .into_any_element(),
            );
        }
        dialogs.extend(self.planner.read(cx).dialog(&self.planner.downgrade()));
        dialogs
    }

    fn render_files(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let build = self.session.read(cx).build();
        let is_poe2 = build.is_some_and(|build| build.game == Game::Poe2);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(theme.colors.hairline)
            .child(file_row(
                "Build file",
                "Opens in Path of Building",
                Button::new("share-save-file", "Save file\u{2026}")
                    .icon(IconName::Download)
                    .disabled(build.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.save_file(cx))),
                cx,
            ))
            .when(is_poe2, |files| {
                files.child(file_row(
                    "Planner files",
                    "Open in the build planner of the game",
                    Button::new("share-planner", "Planner files\u{2026}")
                        .icon(IconName::Download)
                        .on_click(cx.listener(|this, _, _, cx| this.set_planner_open(true, cx))),
                    cx,
                ))
            })
    }
}

/// A kind of file, what it is for, and its button.
fn file_row(
    name: &'static str,
    detail: &'static str,
    button: Button,
    cx: &App,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(name)
                .child(muted(detail, cx).text_size(Theme::get(cx).text.small)),
        )
        .child(button)
}

impl Render for SharePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "share-panel".to_owned())
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.render_code(cx))
            .child(self.render_files(cx))
    }
}
