//! The Import/Export Build tab: build sharing, the build planner export of `PoE` 2, and game data
//! (upstream `ImportTab.lua`).

mod data_dir;
mod export;
mod form;
pub mod mode;
pub mod opened_link;
pub mod planner;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, IntoElement, Render,
    ScrollHandle, SharedString, Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_app::ImportTarget;
use pob_core::Game;
use rubigo::{Select, TextInput, Theme};

use crate::header::game_metadata::GAMES;
use crate::widgets::form::{error_banner, heading};
use crate::widgets::import_code::{ImportCodeBox, ImportedCode};
use crate::workbench::WorkbenchStore;
use data_dir::DataDirForm;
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
}

/// The Import/Export Build tab.
pub struct ImportTab {
    store: Entity<WorkbenchStore>,
    code_field: Entity<TextInput>,
    export: Option<ExportState>,
    code_box: Entity<ImportCodeBox>,
    mode_select: Entity<Select>,
    chosen_mode: Option<ImportMode>,
    submitted_mode: Option<ImportMode>,
    mode_entries_saved: Option<bool>,
    confirming: Option<ImportedCode>,
    sender_notice: Option<SharedString>,
    /// Message of the last failed file dialog. It stays until the next action of the tab, or until
    /// a new build or game replaces the build.
    pick_error: Option<String>,
    pick_error_key: (u64, Game),
    data_dirs: Vec<DataDirForm>,
    planner: Entity<PlannerSection>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ImportTabEvent> for ImportTab {}

impl ImportTab {
    /// Creates the tab for the build of `store`.
    pub fn new(store: Entity<WorkbenchStore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code_field = cx.new(|cx| TextInput::new(window, cx).placeholder("Code").read_only());
        let code_box = cx.new(|cx| {
            ImportCodeBox::new(
                store.clone(),
                "To import a build, enter URL or code here:",
                window,
                cx,
            )
        });
        let mode_select = cx.new(|cx| {
            Select::new("import-mode", ImportMode::entries(false), cx).aria_label("Import mode")
        });
        let planner = cx.new(|cx| PlannerSection::new(store.clone(), window, cx));
        let data_dirs: Vec<_> = GAMES
            .iter()
            .map(|&game| DataDirForm::new(game, window, cx))
            .collect();
        let mut subscriptions = vec![
            cx.observe(&store, |this, _, cx| this.sync(cx)),
            cx.observe(&code_box, |_, _, cx| cx.notify()),
            cx.observe(&planner, |_, _, cx| cx.notify()),
            cx.subscribe(&code_box, Self::on_code_event),
            cx.subscribe(&mode_select, Self::on_mode_event),
        ];
        for form in &data_dirs {
            subscriptions.push(cx.subscribe(&form.input, |this, input, event, cx| {
                this.on_data_dir_input(&input, *event, cx);
            }));
        }
        let key = Self::build_key(&store, cx);
        let mut tab = Self {
            store,
            code_field,
            export: None,
            code_box,
            mode_select,
            chosen_mode: None,
            submitted_mode: None,
            mode_entries_saved: None,
            confirming: None,
            sender_notice: None,
            pick_error: None,
            pick_error_key: key,
            data_dirs,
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

    /// The directory field of the game data of `game`.
    #[must_use]
    pub fn data_dir_input(&self, game: Game) -> Option<&Entity<TextInput>> {
        self.data_dirs
            .iter()
            .find(|form| form.game == game)
            .map(|form| &form.input)
    }

    /// The error of the last failed file dialog.
    #[must_use]
    pub fn pick_error(&self) -> Option<&str> {
        self.pick_error.as_deref()
    }

    /// The result of the last import as comparison.
    #[must_use]
    pub fn sender_notice(&self) -> Option<&str> {
        self.sender_notice.as_deref()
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

    /// The focus handle of the import box, which upstream Ctrl+I focuses.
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
        self.sender_notice = None;
        self.sync_mode(cx);
        cx.notify();
    }

    /// The dialogs of the tab `this`, which the shell draws over the whole window.
    pub fn dialog(&self, this: &WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        self.confirm_dialog(this)
            .or_else(|| self.planner.read(cx).dialog(&self.planner.downgrade()))
    }

    fn build_key(store: &Entity<WorkbenchStore>, cx: &App) -> (u64, Game) {
        let store = store.read(cx);
        (store.build_generation(), store.active_game())
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let key = Self::build_key(&self.store, cx);
        if key != self.pick_error_key {
            self.pick_error_key = key;
            self.pick_error = None;
        }
        let status = self.store.read(cx).status().cloned();
        for form in &self.data_dirs {
            form.sync(status.as_ref(), cx);
        }
        self.sync_mode(cx);
        self.sync_code(cx);
        cx.notify();
    }
}

impl Render for ImportTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let is_poe2 = self
            .store
            .read(cx)
            .build()
            .is_some_and(|build| build.game == Game::Poe2);
        div()
            .id("import-tab")
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .text_size(theme.text.size)
            .line_height(gpui::relative(theme.text.line_height))
            .when_some(self.pick_error.clone(), |el, error| {
                el.child(error_banner(error))
            })
            .child(heading("Build Sharing"))
            .child(self.render_export(cx))
            .child(self.render_import_form(cx))
            .when(is_poe2, |el| el.child(self.planner.clone()))
            .child(heading("Game data"))
            .child(self.render_data_dirs(cx))
    }
}
