//! The export part of upstream "Build Sharing": Generate, Export Support, the code, and Copy.

use gpui::{App, ClipboardItem, Context, IntoElement, div, prelude::*, px};
use pob_session::edit::ExportedBuild;
use rubigo::{Button, Checkbox};

use super::ImportTab;
use crate::session::ExportFeedback;
use crate::widgets::form::{FIELD_WIDTH, actions_row, with_tooltip};

const EXPORT_SUPPORT_TIP: &str = "This is for party play, to export support character, it enables \
                                  the exporting of auras, curses and modifiers to the enemy";

/// The last export of the tab.
pub(super) struct ExportState {
    /// The build revision that the export belongs to. A later revision makes it stale.
    revision: u64,
    exported: ExportedBuild,
    /// Whether Copy took the code. As upstream, a copy empties the code box.
    taken: bool,
}

impl ImportTab {
    /// The share code that the code box shows: the export of the current build until Copy.
    #[must_use]
    pub fn share_code(&self, cx: &App) -> Option<String> {
        let session = self.session.read(cx);
        if session.has_pending_edits() {
            return None;
        }
        let revision = session.build_revision();
        self.export
            .as_ref()
            .filter(|export| export.revision == revision && !export.taken)
            .map(|export| export.exported.share_code.clone())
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

    pub(super) fn render_export(&self, cx: &Context<Self>) -> impl IntoElement {
        let build = self.session.read(cx).build();
        let has_build = build.is_some();
        let export_support = build.is_some_and(|b| b.export_party);
        let has_code = self.share_code(cx).is_some();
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
                    ),
            )
    }
}
