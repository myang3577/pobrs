//! The import panel of the Builds page: one field for a build code, build XML, or a build site
//! link, and what to do with the build.

pub mod mode;
pub mod opened_link;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, IntoElement, Render,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};
use pob_build::{ImportTarget, build_input_game};
use rubigo::{Button, IconName, Modal, Panel, Theme};

use crate::session::{ImportRequest, SessionController};
use crate::widgets::colors;
use crate::widgets::form::{actions_row, muted};
use crate::widgets::import_code::{ImportCodeBox, ImportCodeEvent, ImportedCode};
use mode::ImportMode;

const PLACEHOLDER: &str = "Paste a build code or a link, or drop a file here";
const HELP: &str = "Works with Path of Building codes, links from the build sites, XML files, and \
                    PoE 2 planner files. A build always opens in its own game.";
const REPLACE_WARNING: &str = "The import replaces all data of the open build. You cannot undo it.";

/// Events of the [`ImportPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportPanelEvent {
    /// Import a build. An import to a new build asks about unsaved changes first.
    Import(ImportRequest),
    /// The Compare page has the build.
    Compared,
    /// Choose a build file to open.
    ChooseFile,
}

/// The import panel. Closing the page drops it, which cancels a download.
pub struct ImportPanel {
    session: Entity<SessionController>,
    code_box: Entity<ImportCodeBox>,
    mode: ImportMode,
    submitted_mode: Option<ImportMode>,
    confirming: Option<ImportedCode>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<ImportPanelEvent> for ImportPanel {}

impl ImportPanel {
    /// Creates the panel for the build of `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code_box = cx.new(|cx| {
            ImportCodeBox::bare(
                session.clone(),
                "Build code or link",
                PLACEHOLDER,
                window,
                cx,
            )
        });
        let subscriptions = [
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.observe(&code_box, |_, _, cx| cx.notify()),
            cx.subscribe(&code_box, |this, _, event, cx| match event {
                ImportCodeEvent::Submit => this.submit(cx),
                ImportCodeEvent::Read(imported) => {
                    if let Some(mode) = this.submitted_mode.take() {
                        this.send(imported.clone(), mode, cx);
                    }
                }
            }),
        ];
        Self {
            session,
            code_box,
            mode: ImportMode::default(),
            submitted_mode: None,
            confirming: None,
            _subscriptions: subscriptions,
        }
    }

    /// The field of the panel.
    #[must_use]
    pub const fn code_box(&self) -> &Entity<ImportCodeBox> {
        &self.code_box
    }

    /// The focus handle of the field.
    #[must_use]
    pub fn field_focus(&self, cx: &App) -> FocusHandle {
        self.code_box.read(cx).focus_handle(cx)
    }

    /// Whether the question before an import replaces the open build is shown.
    #[must_use]
    pub const fn is_confirming(&self) -> bool {
        self.confirming.is_some()
    }

    /// What an import does with the build now.
    #[must_use]
    pub fn mode(&self, cx: &App) -> ImportMode {
        if self.mode.is_available(self.has_saved_file(cx)) {
            self.mode
        } else {
            ImportMode::New
        }
    }

    fn has_saved_file(&self, cx: &App) -> bool {
        self.session
            .read(cx)
            .build()
            .is_some_and(|build| build.session.active_build_name.is_some())
    }

    /// Chooses what an import does with the build.
    pub fn choose_mode(&mut self, mode: ImportMode, cx: &mut Context<Self>) {
        self.mode = mode;
        cx.notify();
    }

    /// Imports the build in the field. A link downloads first.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.code_box.read(cx).can_import() {
            return;
        }
        self.submitted_mode = Some(self.mode(cx));
        self.code_box.update(cx, ImportCodeBox::read);
        cx.notify();
    }

    fn send(&mut self, imported: ImportedCode, mode: ImportMode, cx: &mut Context<Self>) {
        match mode {
            ImportMode::Replace if self.is_other_game(&imported.code, cx) => {
                Self::request(imported, ImportTarget::New, cx);
            }
            ImportMode::Replace => self.confirming = Some(imported),
            ImportMode::New => Self::request(imported, ImportTarget::New, cx),
            ImportMode::Compare => {
                let panel = cx.weak_entity();
                self.session.update(cx, |session, cx| {
                    session.add_imported_comparison(
                        imported.code,
                        move |ok, cx| {
                            if ok {
                                let _ = panel.update(cx, |_, cx| {
                                    cx.emit(ImportPanelEvent::Compared);
                                });
                            }
                        },
                        cx,
                    );
                });
            }
        }
        cx.notify();
    }

    /// Whether the build in `code` is of the game that is not open, so that it cannot replace the
    /// open build.
    fn is_other_game(&self, code: &str, cx: &App) -> bool {
        let active_game = self.session.read(cx).active_game();
        build_input_game(code).is_some_and(|game| game != active_game)
    }

    fn request(imported: ImportedCode, target: ImportTarget, cx: &mut Context<Self>) {
        cx.emit(ImportPanelEvent::Import(ImportRequest {
            code: imported.code,
            target,
            import_link: imported.import_link,
        }));
    }

    /// Answers the question before an import replaces the open build.
    pub fn answer_replace(&mut self, replace: bool, cx: &mut Context<Self>) {
        if let Some(imported) = self.confirming.take()
            && replace
        {
            Self::request(imported, ImportTarget::Active, cx);
        }
        cx.notify();
    }

    /// The question before an import replaces the open build, which the shell draws over the
    /// window.
    #[must_use]
    pub fn dialog(&self, this: &WeakEntity<Self>) -> Option<AnyElement> {
        self.confirming.as_ref()?;
        let answer = |replace: bool| {
            let panel = this.clone();
            move |cx: &mut App| {
                let _ = panel.update(cx, |panel, cx| panel.answer_replace(replace, cx));
            }
        };
        let (close, cancel, replace) = (answer(false), answer(false), answer(true));
        Some(
            Modal::new("import-replace", "Replace this build?")
                .w(px(460.))
                .on_close(move |_, cx| close(cx))
                .child(REPLACE_WARNING)
                .footer(
                    Button::new("import-replace-cancel", "Cancel")
                        .on_click(move |_, _, cx| cancel(cx)),
                )
                .footer(
                    Button::new("import-replace-confirm", "Replace")
                        .primary()
                        .on_click(move |_, _, cx| replace(cx)),
                )
                .into_any_element(),
        )
    }

    /// The check of the text, what to do with the build, and Import.
    fn render_actions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let code = self.code_box.read(cx);
        let has_saved_file = self.has_saved_file(cx);
        let chosen = self.mode(cx);
        let modes = ImportMode::ALL
            .into_iter()
            .filter(move |mode| mode.is_available(has_saved_file))
            .map(|mode| {
                Button::new(("import-mode", mode as usize), mode.label())
                    .pressed(mode == chosen)
                    .tooltip(mode.tooltip())
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_mode(mode, cx)))
            });
        actions_row()
            .children(code.state().map(|state| {
                div()
                    .id("import-state")
                    .text_color(if state.valid {
                        colors::ok()
                    } else {
                        colors::danger()
                    })
                    .child(state.text)
            }))
            .child(div().flex_1())
            .children(modes)
            .child(
                Button::new("import-submit", code.import_label())
                    .icon(IconName::Import)
                    .primary()
                    .disabled(!code.can_import())
                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
            )
    }
}

impl Render for ImportPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let is_empty = self.code_box.read(cx).input().is_empty();
        let field = div()
            .debug_selector(|| "import-field".to_owned())
            .flex_1()
            .min_w_0()
            .child(self.code_box.clone());
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(field)
            .when(!is_empty, |row| {
                row.child(
                    Button::new("import-clear", "Clear")
                        .icon_only(IconName::X)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.code_box.update(cx, |code, cx| code.set_text("", cx));
                        })),
                )
            })
            .child(
                Button::new("import-file", "Open a file\u{2026}")
                    .icon(IconName::FolderOpen)
                    .tooltip("Open a build XML file or a PoE 2 planner file")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ImportPanelEvent::ChooseFile))),
            );
        let panel = Panel::new("Import a build")
            .icon(IconName::Import, theme.colors.accent)
            .flex_none()
            .child(div().flex().flex_col().gap(px(12.)).child(row).map(|body| {
                if is_empty {
                    body.child(muted(HELP, cx))
                } else {
                    body.child(self.render_actions(cx))
                }
            }));
        div()
            .debug_selector(|| "import-panel".to_owned())
            .child(panel)
    }
}
