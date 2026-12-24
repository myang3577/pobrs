//! `Import Tree` and `Export Tree` passive skill tree URL modals.

use gpui::{
    AppContext, ClipboardItem, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Task, Window, px,
};
use rubigo::{Button, TextInput, TextInputEvent};

use super::list::render_inline_error;
use crate::dialogs::form_helpers::{dialog_modal_no_close, done_button, labeled_field};
use crate::session::SessionController;

/// Events emitted by [`ImportTreeDialog`] and [`ExportTreeDialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeUrlEvent {
    /// Close the URL dialog and return to `Manage Passive Trees`.
    Close,
}

/// Modal dialog for importing a passive skill tree link as a new tree spec.
pub struct ImportTreeDialog {
    session: Entity<SessionController>,
    title_input: Entity<TextInput>,
    url_input: Entity<TextInput>,
    error: Option<String>,
    importing: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<TreeUrlEvent> for ImportTreeDialog {}

impl ImportTreeDialog {
    /// Creates an `Import Tree` dialog bound to `session`.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title_input = cx.new(|cx| TextInput::new(window, cx));
        let url_input = cx.new(|cx| TextInput::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&title_input, window, |this, _, event, window, cx| {
                this.on_input_event(*event, window, cx);
            }),
            cx.subscribe_in(&url_input, window, |this, _, event, window, cx| {
                this.on_input_event(*event, window, cx);
            }),
        ];
        Self {
            session,
            title_input,
            url_input,
            error: None,
            importing: false,
            _subscriptions: subscriptions,
        }
    }

    /// Current inline error message, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Sets the tree name input value.
    pub fn set_title(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.title_input
            .update(cx, |input, cx| input.set_text(value, cx));
        self.error = None;
        cx.notify();
    }

    /// Sets the tree URL input value.
    pub fn set_url(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.url_input
            .update(cx, |input, cx| input.set_text(value, cx));
        self.error = None;
        cx.notify();
    }

    /// Submits the import request, trimming both fields.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if self.importing {
            return;
        }
        let title = self.title_input.read(cx).text().trim().to_owned();
        let url = self.url_input.read(cx).text().trim().to_owned();
        if title.is_empty() || url.is_empty() {
            self.error = Some("Enter a name and a passive skill tree URL.".to_owned());
            cx.notify();
            return;
        }
        self.importing = true;
        self.error = None;
        self.title_input
            .update(cx, |f, cx| f.set_disabled(true, cx));
        self.url_input.update(cx, |f, cx| f.set_disabled(true, cx));
        let weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.import_tree_url(
                url,
                title,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.importing = false;
                        this.title_input
                            .update(cx, |f, cx| f.set_disabled(false, cx));
                        this.url_input.update(cx, |f, cx| f.set_disabled(false, cx));
                        match result {
                            Ok(()) => cx.emit(TreeUrlEvent::Close),
                            Err(err) => {
                                this.error = Some(err);
                                cx.notify();
                            }
                        }
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    fn on_input_event(&mut self, event: TextInputEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event {
            TextInputEvent::Change => {
                self.error = None;
                cx.notify();
            }
            TextInputEvent::Submit => self.submit(cx),
            TextInputEvent::Cancel => cx.emit(TreeUrlEvent::Close),
        }
    }
}

impl Render for ImportTreeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = !self.importing
            && !self.title_input.read(cx).text().trim().is_empty()
            && !self.url_input.read(cx).text().trim().is_empty();
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(TreeUrlEvent::Close);
        let cancel_ent = cx.entity().downgrade();
        let submit_ent = cx.entity().downgrade();

        let mut modal =
            dialog_modal_no_close("import-tree-modal", "Import Tree", 520., emit_close, cx)
                .child(labeled_field(
                    "Enter name for this passive tree:",
                    self.title_input.clone(),
                    cx,
                ))
                .child(labeled_field(
                    "Enter passive tree link:",
                    self.url_input.clone(),
                    cx,
                ));

        if let Some(err) = &self.error {
            modal = modal.child(render_inline_error(err, cx));
        }

        modal
            .footer(
                Button::new("import-tree-submit", "Import")
                    .primary()
                    .disabled(!ready)
                    .on_click(move |_, _, cx| {
                        let _ = submit_ent.update(cx, Self::submit);
                    }),
            )
            .footer(
                Button::new("import-tree-cancel", "Cancel")
                    .disabled(self.importing)
                    .on_click(move |_, _, cx| {
                        let _ = cancel_ent.update(cx, |_, cx| cx.emit(TreeUrlEvent::Close));
                    }),
            )
    }
}

/// Modal dialog exporting the active passive skill tree as a shareable link.
pub struct ExportTreeDialog {
    session: Entity<SessionController>,
    url_input: Entity<TextInput>,
    url: String,
    loaded_revision: u64,
    error: Option<String>,
    export_task: Option<Task<()>>,
    _subscription: Subscription,
}

impl EventEmitter<TreeUrlEvent> for ExportTreeDialog {}

impl ExportTreeDialog {
    /// Creates an `Export Tree` dialog and begins exporting the active spec's URL.
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let url_input = cx.new(|cx| TextInput::new(window, cx).read_only());
        let subscription = cx.observe(&session, |this, _, cx| {
            let rev = this.session.read(cx).build_revision();
            if rev != this.loaded_revision {
                this.reload(cx);
            }
        });
        let mut dialog = Self {
            session,
            url_input,
            url: String::new(),
            loaded_revision: 0,
            error: None,
            export_task: None,
            _subscription: subscription,
        };
        dialog.reload(cx);
        dialog
    }

    /// Exported passive tree URL once loaded (empty while reloading).
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Copies the loaded URL to the system clipboard.
    pub fn copy_url(&self, cx: &mut Context<Self>) {
        if !self.url.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.url.clone()));
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let revision = self.session.read(cx).build_revision();
        self.loaded_revision = revision;
        self.url.clear();
        self.error = None;
        self.url_input
            .update(cx, |field, cx| field.set_text("", cx));
        let query = self
            .session
            .read(cx)
            .query(pob_session::BuildSession::export_active_tree_url, cx);
        self.export_task = Some(cx.spawn(async move |this, cx| {
            let result = query.await;
            let _ = this.update(cx, |dialog, cx| {
                if dialog.loaded_revision != revision {
                    return;
                }
                match result {
                    Ok(url) => {
                        dialog.url.clone_from(&url);
                        dialog.url_input.update(cx, |field, cx| {
                            field.set_text(url, cx);
                            field.select_all_text(cx);
                        });
                    }
                    Err(err) => dialog.error = Some(err.to_string()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for ExportTreeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_copy = !self.url.is_empty();
        let emit_close = |_: &mut Self, cx: &mut Context<Self>| cx.emit(TreeUrlEvent::Close);
        let copy_ent = cx.entity().downgrade();

        let mut modal =
            dialog_modal_no_close("export-tree-modal", "Export Tree", 520., emit_close, cx).child(
                labeled_field("Passive tree link:", self.url_input.clone(), cx).min_w(px(252.)),
            );

        if let Some(err) = &self.error {
            modal = modal.child(render_inline_error(err, cx));
        }

        modal
            .footer(
                Button::new("export-tree-copy", "Copy")
                    .disabled(!can_copy)
                    .on_click(move |_, _, cx| {
                        let _ = copy_ent.update(cx, |this, cx| this.copy_url(cx));
                    }),
            )
            .footer(done_button("export-tree-done", emit_close, cx))
    }
}
