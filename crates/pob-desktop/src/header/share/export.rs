//! The code of the build, its upload to the share site, and the build file.

use gpui::{App, ClipboardItem, Context, IntoElement, Task, div, prelude::*, px};
use pob_session::SessionError;
use pob_session::edit::ExportedBuild;
use pob_session::import::share_build_code;
use rubigo::{Button, Checkbox, IconName};

use super::SharePanel;
use crate::widgets::document_list::rules::name_of;
use crate::widgets::form::{actions_row, with_tooltip};
use crate::windows::prompts::prompt_for_new_file;

#[cfg(test)]
mod tests;

const PARTY_SUPPORT_TIP: &str = "The code then also has the auras, the curses, and the enemy \
                                 modifiers of the build, for the Party page of another player";
const SHARE_TIP: &str = "Uploads the code to pobb.in and copies the link. Anyone with the link can \
                         open the build.";

/// The last export of the panel.
pub(super) struct ExportState {
    /// The build revision that the export belongs to. A later revision makes it stale.
    revision: u64,
    exported: ExportedBuild,
    /// Whether the clipboard got the text that the field shows.
    copied: bool,
    /// The upload of the code by Share.
    upload: Option<Upload>,
}

/// The upload of an export to the share site.
enum Upload {
    /// The upload runs. A new export drops the task, and then the result does not show.
    Running { _task: Task<()> },
    /// The link to the build on the share site.
    Done(String),
}

impl SharePanel {
    /// The text that the field shows: the code of the current build, or its link after an upload.
    #[must_use]
    pub fn share_code(&self, cx: &App) -> Option<String> {
        if self.session.read(cx).has_pending_edits() {
            return None;
        }
        self.current_export(cx).map(|export| match &export.upload {
            Some(Upload::Done(link)) => link.clone(),
            _ => export.exported.share_code.clone(),
        })
    }

    /// Whether an upload can start: the field shows a code that is not uploaded.
    #[must_use]
    pub fn can_share(&self, cx: &App) -> bool {
        self.share_code(cx).is_some()
            && self
                .export
                .as_ref()
                .is_some_and(|export| export.upload.is_none())
    }

    /// Whether an upload runs.
    #[must_use]
    pub fn is_sharing(&self) -> bool {
        self.export
            .as_ref()
            .is_some_and(|export| matches!(export.upload, Some(Upload::Running { .. })))
    }

    /// The export of the current build revision.
    fn current_export(&self, cx: &App) -> Option<&ExportState> {
        let revision = self.session.read(cx).build_revision();
        self.export
            .as_ref()
            .filter(|export| export.revision == revision)
    }

    /// Keeps the code of the build while the panel shows: a change of the build exports it again.
    pub(super) fn follow_build(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let revision = session.build_revision();
        let can_export = session.build().is_some() && !session.has_pending_edits();
        if self.is_shown
            && can_export
            && self.current_export(cx).is_none()
            && self.exporting != Some(revision)
        {
            self.exporting = Some(revision);
            self.generate(cx);
        }
        self.sync_code(cx);
        cx.notify();
    }

    /// Shows the current text in the field.
    fn sync_code(&self, cx: &mut Context<Self>) {
        let code = self.share_code(cx).unwrap_or_default();
        self.code_field.update(cx, |field, cx| {
            if field.text().as_ref() != code {
                field.set_text(code.clone(), cx);
            }
            field.set_disabled(code.is_empty(), cx);
        });
    }

    fn generate(&self, cx: &mut Context<Self>) {
        let panel = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.export_for_sharing(
                move |revision, exported, cx| {
                    let _ = panel.update(cx, |this, cx| {
                        this.export = Some(ExportState {
                            revision,
                            exported,
                            copied: false,
                            upload: None,
                        });
                        this.sync_code(cx);
                        cx.notify();
                    });
                },
                cx,
            );
        });
    }

    /// Copies the text of the field.
    pub fn copy_code(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.share_code(cx) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        if let Some(export) = self.export.as_mut() {
            export.copied = true;
        }
        cx.notify();
    }

    /// Asks for a file and writes the build XML to it. The name and the unsaved changes of the
    /// build stay.
    pub fn save_file(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some(build) = session.build() else {
            return;
        };
        let suggested = build
            .session
            .active_build_name
            .as_deref()
            .map(|name| format!("{}.xml", name_of(name)));
        let dir = session.build_session().library().builds_dir();
        let picked = prompt_for_new_file(&dir, suggested.as_deref(), cx);
        self.file_task = Some(cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |this, cx| {
                this.session.update(cx, |session, cx| match picked {
                    Ok(Some(path)) => {
                        let session_weak = cx.weak_entity();
                        session.export_build_file(
                            path,
                            move |result, cx| {
                                let _ = session_weak.update(cx, |session, cx| match result {
                                    Ok(notice) => session.set_notice(notice, cx),
                                    Err(message) => session.set_error(message, cx),
                                });
                            },
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(message) => {
                        session.set_error(format!("Couldn't open the file picker: {message}"), cx);
                    }
                });
            });
        }));
    }

    /// Uploads the code to pobb.in, then copies the link and shows it in the field.
    pub fn share(&mut self, cx: &mut Context<Self>) {
        self.share_with(share_build_code, cx);
    }

    pub(crate) fn share_with(
        &mut self,
        upload: impl FnOnce(&str) -> Result<String, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.can_share(cx) {
            return;
        }
        let Some(export) = self.export.as_mut() else {
            return;
        };
        let code = export.exported.share_code.clone();
        let uploaded = cx.background_executor().spawn(async move { upload(&code) });
        let task = cx.spawn(async move |this, cx| {
            let result = uploaded.await;
            let _ = this.update(cx, |this, cx| this.finish_share(result, cx));
        });
        export.upload = Some(Upload::Running { _task: task });
        cx.notify();
    }

    /// Shows the result of the running upload. A change of the build in the meantime drops it.
    fn finish_share(&mut self, result: Result<String, SessionError>, cx: &mut Context<Self>) {
        let is_current = self.current_export(cx).is_some();
        let Some(export) = self.export.as_mut() else {
            return;
        };
        export.upload = None;
        if !is_current {
            cx.notify();
            return;
        }
        match result {
            Ok(link) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                self.session.update(cx, |session, cx| {
                    session.set_notice(format!("Build link copied to clipboard: {link}"), cx);
                });
                export.upload = Some(Upload::Done(link));
                export.copied = true;
            }
            Err(err) => {
                self.session.update(cx, |session, cx| {
                    session.set_error(format!("Couldn't share build: {err}"), cx);
                });
            }
        }
        self.sync_code(cx);
        cx.notify();
    }

    pub(super) fn render_code(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let build = self.session.read(cx).build();
        let party_support = build.is_some_and(|build| build.export_party);
        let has_code = self.share_code(cx).is_some();
        let shown = self.current_export(cx);
        let is_link = shown.is_some_and(|export| matches!(export.upload, Some(Upload::Done(_))));
        let (copy_label, copy_icon) = if shown.is_some_and(|export| export.copied) {
            ("Copied", IconName::Check)
        } else if is_link {
            ("Copy link", IconName::Copy)
        } else {
            ("Copy code", IconName::Copy)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(|| "share-code".to_owned())
                            .flex_1()
                            .min_w_0()
                            .child(self.code_field.clone()),
                    )
                    .child(
                        Button::new("share-copy", copy_label)
                            .icon(copy_icon)
                            .primary()
                            .disabled(!has_code)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_code(cx))),
                    ),
            )
            .child(
                actions_row()
                    .child(
                        Button::new(
                            "share-link",
                            if self.is_sharing() {
                                "Creating\u{2026}"
                            } else {
                                "Create a link"
                            },
                        )
                        .icon(IconName::Link)
                        .tooltip(SHARE_TIP)
                        .disabled(!self.can_share(cx))
                        .on_click(cx.listener(|this, _, _, cx| this.share(cx))),
                    )
                    .child(
                        Button::new("share-save-file", "Save a file")
                            .icon(IconName::Download)
                            .tooltip("Saves the build as an XML file for Path of Building")
                            .disabled(build.is_none())
                            .on_click(cx.listener(|this, _, _, cx| this.save_file(cx))),
                    ),
            )
            .child(
                with_tooltip(
                    "share-party-support-tip",
                    PARTY_SUPPORT_TIP,
                    Checkbox::new(
                        "share-party-support",
                        "Export as a party support build",
                        party_support,
                    )
                    .disabled(build.is_none())
                    .on_change(cx.listener(|this, value: &bool, _, cx| {
                        let value = *value;
                        this.session.update(cx, |session, cx| {
                            session.set_export_support(value, cx);
                        });
                    })),
                )
                .debug_selector(|| "share-party-support".to_owned()),
            )
    }
}
