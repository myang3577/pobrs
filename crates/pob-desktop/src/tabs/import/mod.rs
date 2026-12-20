//! The Import/Export Build tab (upstream `ImportTab.lua`).

mod data_status;
mod export;
mod form;
pub mod mode;
pub mod opened_link;
pub mod planner;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, IntoElement, Render,
    ScrollHandle, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_build::ImportTarget;
use pob_core::Game;
use rubigo::{ScrollArea, ScrollAxes, Select, TextInput, Theme};

use crate::session::SessionController;
use crate::widgets::form::heading;
use crate::widgets::import_code::{ImportCodeBox, ImportedCode};
use data_status::render_data_status;
use export::ExportState;
use mode::ImportMode;
use planner::PlannerSection;

/// A build that the user asked to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    /// Share code or XML.
    pub code: String,
    /// Where the build goes.
    pub target: ImportTarget,
    /// The build site link that the build came from.
    pub import_link: Option<String>,
}

/// Events of the [`ImportTab`] for the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportTabEvent {
    /// Import a build. An import to a new build asks about unsaved changes first.
    Import(ImportRequest),
    /// The import box added a build to the Compare tab. Upstream then opens the Compare tab.
    Compared,
}

/// The Import/Export Build tab.
pub struct ImportTab {
    session: Entity<SessionController>,
    code_field: Entity<TextInput>,
    export: Option<ExportState>,
    code_box: Entity<ImportCodeBox>,
    mode_select: Entity<Select>,
    chosen_mode: Option<ImportMode>,
    submitted_mode: Option<ImportMode>,
    mode_entries_saved: Option<bool>,
    confirming: Option<ImportedCode>,
    planner: Entity<PlannerSection>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ImportTabEvent> for ImportTab {}

impl ImportTab {
    /// Creates the tab for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code_field = cx.new(|cx| {
            TextInput::new(window, cx)
                .placeholder("Code")
                .read_only()
                .select_all_on_click()
        });
        let code_box = cx.new(|cx| {
            ImportCodeBox::new(
                session.clone(),
                "To import a build, enter URL or code here:",
                window,
                cx,
            )
        });
        let mode_select = cx.new(|cx| {
            Select::new("import-mode", ImportMode::entries(false), cx).aria_label("Import mode")
        });
        let planner = cx.new(|cx| PlannerSection::new(session.clone(), window, cx));
        let subscriptions = vec![
            cx.observe(&session, |this, _, cx| this.sync(cx)),
            cx.observe(&code_box, |_, _, cx| cx.notify()),
            cx.observe(&planner, |_, _, cx| cx.notify()),
            cx.subscribe(&code_box, Self::on_code_event),
            cx.subscribe(&mode_select, Self::on_mode_event),
        ];
        let mut tab = Self {
            session,
            code_field,
            export: None,
            code_box,
            mode_select,
            chosen_mode: None,
            submitted_mode: None,
            mode_entries_saved: None,
            confirming: None,
            planner,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        tab.sync(cx);
        tab
    }

    /// The import box.
    #[must_use]
    pub const fn code_box(&self) -> &Entity<ImportCodeBox> {
        &self.code_box
    }

    /// The build planner section of `PoE` 2 builds.
    #[must_use]
    pub const fn planner(&self) -> &Entity<PlannerSection> {
        &self.planner
    }

    /// The import mode list.
    #[must_use]
    pub const fn mode_select(&self) -> &Entity<Select> {
        &self.mode_select
    }

    /// The read-only share code field.
    #[must_use]
    pub const fn code_field(&self) -> &Entity<TextInput> {
        &self.code_field
    }

    /// Whether an import to the active build waits for its confirmation.
    #[must_use]
    pub const fn is_confirming(&self) -> bool {
        self.confirming.is_some()
    }

    /// Whether a dialog of the tab is open.
    #[must_use]
    pub fn has_dialog(&self, cx: &App) -> bool {
        self.confirming.is_some() || self.planner.read(cx).message_text().is_some()
    }

    /// The focus handle of the import box. A pasted build code puts the focus there.
    #[must_use]
    pub fn import_focus_handle(&self, cx: &App) -> FocusHandle {
        self.code_box.read(cx).focus_handle(cx)
    }

    /// Resets the import form and cancels any download when the user leaves the tab.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.code_box.update(cx, |box_, cx| box_.set_text("", cx));
        self.chosen_mode = None;
        self.submitted_mode = None;
        self.confirming = None;
        self.sync_mode(cx);
        cx.notify();
    }

    /// The dialogs of the tab `this`, which the shell draws over the whole window.
    pub fn dialog(&self, this: &WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        self.confirm_dialog(this)
            .or_else(|| self.planner.read(cx).dialog(&self.planner.downgrade()))
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        self.sync_mode(cx);
        self.sync_code(cx);
        cx.notify();
    }
}

impl Render for ImportTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let is_poe2 = self
            .session
            .read(cx)
            .build()
            .is_some_and(|build| build.game == Game::Poe2);
        div()
            .scroll_area("import-tab", ScrollAxes::Vertical, &self.scroll)
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .min_h_0()
            .text_size(theme.text.size)
            .line_height(gpui::relative(theme.text.line_height))
            .child(heading("Build Sharing"))
            .child(self.render_export(cx))
            .child(self.render_import_form(cx))
            .when(is_poe2, |el| el.child(self.planner.clone()))
            .child(heading("Game data"))
            .child(render_data_status(self.session.read(cx).status()))
    }
}
