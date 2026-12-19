//! The export part of upstream "Build Sharing": Generate, Export Support, the code, Copy, and
//! Share.

use gpui::{App, ClipboardItem, Context, IntoElement, Task, div, prelude::*, px};
use pob_session::SessionError;
use pob_session::edit::ExportedBuild;
use pob_session::import::{SHARE_SITE, share_build_code};
use rubigo::{Button, Checkbox};

use super::ImportTab;
use crate::session::ExportFeedback;
use crate::widgets::form::{FIELD_WIDTH, actions_row, with_tooltip};

#[cfg(test)]
mod tests;

const EXPORT_SUPPORT_TIP: &str = "This is for party play, to export support character, it enables \
                                  the exporting of auras, curses and modifiers to the enemy";
const SHARE_TIP: &str = "Uploads the code to pobb.in and copies the link. Anyone with the link can \
                         open the build.";

/// The last export of the tab.
pub(super) struct ExportState {
    /// The build revision that the export belongs to. A later revision makes it stale.
    revision: u64,
    exported: ExportedBuild,
    /// Whether Copy took the code. As upstream, a copy empties the code box.
    taken: bool,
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

impl ImportTab {
    /// The share code that the code box shows: the export of the current build, or its link after
    /// Share, until Copy.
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

    /// Whether Share can upload the code: the code box shows a code that is not uploaded.
    #[must_use]
    pub fn can_share(&self, cx: &App) -> bool {
        self.share_code(cx).is_some()
            && self
                .export
                .as_ref()
                .is_some_and(|export| export.upload.is_none())
    }

    /// Whether a Share upload runs.
    #[must_use]
    pub fn is_sharing(&self) -> bool {
        self.export
            .as_ref()
            .is_some_and(|export| matches!(export.upload, Some(Upload::Running { .. })))
    }

    /// The export of the current build revision, until Copy takes it.
    fn current_export(&self, cx: &App) -> Option<&ExportState> {
        let revision = self.session.read(cx).build_revision();
        self.export
            .as_ref()
            .filter(|export| export.revision == revision && !export.taken)
    }

    /// Shows the current share code in the read-only code box.
    pub(super) fn sync_code(&self, cx: &mut Context<Self>) {
        let code = self.share_code(cx).unwrap_or_default();
        self.code_field.update(cx, |field, cx| {
            if field.text().as_ref() != code {
                field.set_text(code.clone(), cx);
            }
            field.set_disabled(code.is_empty(), cx);
        });
    }

    /// Generates the share code of the build (upstream Generate).
    pub fn generate(&mut self, cx: &mut Context<Self>) {
        let tab = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.export_for_sharing(
                ExportFeedback::Banners,
                move |revision, exported, cx| {
                    let Some(exported) = exported else {
                        return;
                    };
                    let _ = tab.update(cx, |this, cx| {
                        this.export = Some(ExportState {
                            revision,
                            exported,
                            taken: false,
                            upload: None,
                        });
                        if this.share_code(cx).is_some() {
                            this.session.update(cx, |session, cx| {
                                session.set_notice("Exported the active build.", cx);
                            });
                        }
                        this.sync_code(cx);
                        cx.notify();
                    });
                },
                cx,
            );
        });
    }

    /// Copies the share code, which empties the code box as upstream.
    pub fn copy_code(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.share_code(cx) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        if let Some(export) = self.export.as_mut() {
            export.taken = true;
        }
        self.sync_code(cx);
        cx.notify();
    }

    /// Uploads the share code to pobb.in (upstream Share), then copies the link and shows it in the
    /// code box.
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
                    session.set_notice(format!("Copied the link to the build: {link}"), cx);
                });
                export.upload = Some(Upload::Done(link));
            }
            Err(err) => {
                self.session.update(cx, |session, cx| {
                    session.set_error(format!("Could not share the build. {err}"), cx);
                });
            }
        }
        self.sync_code(cx);
        cx.notify();
    }

    pub(super) fn render_export(&self, cx: &Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build();
        let has_build = build.is_some();
        let export_support = build.is_some_and(|b| b.export_party);
        let has_code = self.share_code(cx).is_some();
        let sharing = self.is_sharing();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                actions_row()
                    .child("Generate a code to share this build with other Path of Building users:")
                    .child(
                        Button::new("export-generate", "Generate")
                            .disabled(!has_build)
                            .on_click(cx.listener(|this, _, _, cx| this.generate(cx))),
                    )
                    .child(
                        with_tooltip(
                            "export-support-tip",
                            EXPORT_SUPPORT_TIP,
                            Checkbox::new("export-support", "Export Support", export_support)
                                .label_before()
                                .disabled(!has_build)
                                .on_change(cx.listener(|this, value: &bool, _, cx| {
                                    let value = *value;
                                    this.session.update(cx, |session, cx| {
                                        session.set_export_support(value, cx);
                                    });
                                })),
                        )
                        .debug_selector(|| "export-support".to_owned()),
                    ),
            )
            .child(
                actions_row()
                    .child(div().w(px(FIELD_WIDTH)).child(self.code_field.clone()))
                    .child(
                        Button::new("export-copy", "Copy")
                            .disabled(!has_code)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_code(cx))),
                    )
                    .child(
                        Button::new("export-share", if sharing { "Sharing…" } else { "Share" })
                            .aria_label(format!("Share to {SHARE_SITE}"))
                            .tooltip(SHARE_TIP)
                            .disabled(!self.can_share(cx))
                            .on_click(cx.listener(|this, _, _, cx| this.share(cx))),
                    ),
            )
    }
}
