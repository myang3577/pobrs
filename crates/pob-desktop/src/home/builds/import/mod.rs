//! The import panel of the Builds page: one field for a build code, build XML, a planner file, or
//! a build site link. It reads the build, shows what it is, and asks what to do with it.

pub mod mode;
pub mod opened_link;
mod render;

use std::sync::mpsc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Subscription, Task, Window,
};
use pob_build::{BuildPreview, SetKind};

use crate::header::Portrait;
use crate::session::{EditOutcome, ImportRequest, SessionController};
use crate::widgets::import_code::{ImportCodeBox, ImportCodeEvent, ImportedCode};
use mode::{ImportMode, added_notice};

const PLACEHOLDER: &str = "Paste a build code or a link, or drop a file here";
/// The time without a change of a link before it downloads, so that a link that the user still
/// types does not.
const LINK_DELAY: Duration = Duration::from_millis(400);

/// Events of the [`ImportPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportPanelEvent {
    /// Import a new build, after the question about unsaved changes.
    Import(ImportRequest),
    /// The open build has the chosen parts.
    Added,
    /// The Compare page has the build.
    Compared,
    /// Choose a build file to read.
    ChooseFile,
}

/// The build that the panel read from the field.
struct Source {
    imported: ImportedCode,
    preview: BuildPreview,
    portrait: Option<Portrait>,
}

/// The import panel. Closing the page drops it, which cancels a download.
pub struct ImportPanel {
    session: Entity<SessionController>,
    code_box: Entity<ImportCodeBox>,
    mode: ImportMode,
    /// The parts of the build that the user does not want in the open build.
    left_out: Vec<SetKind>,
    source: Option<Source>,
    /// Why the build cannot be read, or why the open build did not get its parts.
    error: Option<String>,
    /// Whether the import starts when the panel has read the build.
    is_submitted: bool,
    /// Whether the open build gets the parts now.
    is_adding: bool,
    task: Option<Task<()>>,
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
                ImportCodeEvent::Change => this.forget_source(cx),
                ImportCodeEvent::Checked => this.read(cx),
                ImportCodeEvent::Submit => this.submit(cx),
                ImportCodeEvent::Read(imported) => this.preview(imported.clone(), cx),
            }),
        ];
        Self {
            session,
            code_box,
            mode: ImportMode::default(),
            left_out: Vec::new(),
            source: None,
            error: None,
            is_submitted: false,
            is_adding: false,
            task: None,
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

    /// What the build in the field has. `None` until the panel has read it.
    #[must_use]
    pub fn build_preview(&self) -> Option<&BuildPreview> {
        self.source.as_ref().map(|source| &source.preview)
    }

    /// Why the last read or import failed.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// What an import does with the build now. A build of the game that is not open is always a
    /// new build.
    #[must_use]
    pub fn mode(&self, cx: &App) -> ImportMode {
        if self.source.is_none() || self.has_modes(cx) {
            self.mode
        } else {
            ImportMode::New
        }
    }

    /// Whether the build in the field is of the game of the open build.
    fn has_modes(&self, cx: &App) -> bool {
        let open_game = self.session.read(cx).build().map(|build| build.game);
        let game = self.build_preview().map(|preview| preview.game);
        game.is_some() && game == open_game
    }

    /// Chooses what an import does with the build.
    pub fn choose_mode(&mut self, mode: ImportMode, cx: &mut Context<Self>) {
        self.mode = mode;
        cx.notify();
    }

    /// The parts of the build that the open build gets.
    #[must_use]
    pub fn chosen_parts(&self) -> Vec<SetKind> {
        let parts = self.build_preview().map_or(&[][..], |build| &build.parts);
        parts
            .iter()
            .copied()
            .filter(|part| !self.left_out.contains(part))
            .collect()
    }

    /// Chooses whether the open build gets `part`.
    pub fn choose_part(&mut self, part: SetKind, wanted: bool, cx: &mut Context<Self>) {
        self.left_out.retain(|&left_out| left_out != part);
        if !wanted {
            self.left_out.push(part);
        }
        cx.notify();
    }

    fn forget_source(&mut self, cx: &mut Context<Self>) {
        self.source = None;
        self.error = None;
        self.left_out.clear();
        self.is_submitted = false;
        self.task = None;
        cx.notify();
    }

    /// Reads the build of a checked text. A link downloads after a short time, or at once when
    /// the user already pressed Import.
    fn read(&mut self, cx: &mut Context<Self>) {
        if !self.code_box.read(cx).can_import() {
            self.is_submitted = false;
        } else if self.code_box.read(cx).is_link() && !self.is_submitted {
            self.task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LINK_DELAY).await;
                let _ = this.update(cx, |this, cx| {
                    this.code_box.update(cx, ImportCodeBox::read);
                });
            }));
        } else {
            self.code_box.update(cx, ImportCodeBox::read);
        }
        cx.notify();
    }

    fn preview(&mut self, imported: ImportedCode, cx: &mut Context<Self>) {
        let read = {
            let code = imported.code.clone();
            self.session
                .read(cx)
                .query(move |session| session.preview_build_input(&code), cx)
        };
        self.task = Some(cx.spawn(async move |this, cx| {
            let preview = match read.await {
                Ok(preview) => preview,
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.is_submitted = false;
                        this.error = Some(err.to_string());
                        cx.notify();
                    });
                    return;
                }
            };
            let game = preview.game;
            let Ok(art) = this.update(cx, |this, cx| {
                this.source = Some(Source {
                    imported,
                    preview,
                    portrait: None,
                });
                if this.is_submitted {
                    this.import(cx);
                }
                cx.notify();
                this.session.read(cx).query(
                    move |session| session.assets().game_asset_manifest(game),
                    cx,
                )
            }) else {
                return;
            };
            // A build without art shows an empty frame.
            if let Ok(Some(manifest)) = art.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(source) = &mut this.source {
                        let build = &source.preview;
                        let names = [&build.ascend_class_name, &build.class_name];
                        let names = names.into_iter().flatten().map(String::as_str);
                        source.portrait = Portrait::of(names, &manifest);
                        cx.notify();
                    }
                });
            }
        }));
    }

    /// Whether Import does something now.
    #[must_use]
    pub fn can_submit(&self, cx: &App) -> bool {
        if self.source.is_some() {
            let has_parts = self.mode(cx) != ImportMode::Into || !self.chosen_parts().is_empty();
            has_parts && !self.is_adding
        } else {
            self.error.is_none() && self.code_box.read(cx).can_import()
        }
    }

    /// Imports the build in the field, once the panel has read it.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if self.source.is_some() {
            if self.can_submit(cx) {
                self.import(cx);
            }
        } else if !self.code_box.read(cx).input().is_empty() && self.error.is_none() {
            self.is_submitted = true;
            self.code_box.update(cx, ImportCodeBox::read);
        }
        cx.notify();
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        self.is_submitted = false;
        self.error = None;
        let mode = self.mode(cx);
        let Some(source) = &self.source else {
            return;
        };
        let ImportedCode { code, import_link } = source.imported.clone();
        match mode {
            ImportMode::New => {
                cx.emit(ImportPanelEvent::Import(ImportRequest {
                    code,
                    import_link,
                }));
            }
            ImportMode::Into => self.add_parts(code, cx),
            ImportMode::Compare => {
                let panel = cx.weak_entity();
                self.session.update(cx, |session, cx| {
                    session.add_imported_comparison(
                        code,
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
    }

    /// Adds the chosen parts to the open build, in one undo step.
    fn add_parts(&mut self, code: String, cx: &mut Context<Self>) {
        let parts = self.chosen_parts();
        if parts.is_empty() {
            return;
        }
        self.is_adding = true;
        let (send, receive) = mpsc::channel();
        let panel = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            let wanted = parts.clone();
            session.run_edit_then(
                move |session| {
                    let mut warnings = Vec::new();
                    let view = session.import_build_parts(&code, &wanted, &mut warnings)?;
                    let _ = send.send(warnings);
                    Ok(view)
                },
                move |outcome, session, cx| {
                    if outcome == EditOutcome::Applied {
                        let warnings = receive.try_recv().unwrap_or_default();
                        session.set_notice(added_notice(&parts, &warnings), cx);
                    }
                    let _ = panel.update(cx, |this, cx| {
                        this.is_adding = false;
                        match outcome {
                            EditOutcome::Applied => cx.emit(ImportPanelEvent::Added),
                            EditOutcome::Failed(message) => this.error = Some(message),
                            EditOutcome::Dropped => {}
                        }
                        cx.notify();
                    });
                },
                cx,
            );
        });
    }
}
