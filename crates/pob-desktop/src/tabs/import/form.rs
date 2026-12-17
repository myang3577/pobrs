//! The import part of upstream "Build Sharing": the import box, the import mode, and Import.

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, SharedString, WeakEntity, div, prelude::*, px,
};
use pob_app::ImportTarget;
use rubigo::{Button, Modal, Select, SelectEvent};

use super::mode::ImportMode;
use super::{ImportRequest, ImportTab, ImportTabEvent};
use crate::widgets::form::{actions_row, info_banner};
use crate::widgets::import_code::{ImportCodeBox, ImportCodeEvent, ImportedCode};

const COMPARED: &str = "Added the imported build to the Compare tab.";

/// The label of the Import button, which upstream changes while it downloads a build.
const fn import_label(fetching: bool) -> &'static str {
    if fetching {
        "Retrieving paste.."
    } else {
        "Import"
    }
}

impl ImportTab {
    /// The mode in effect for the active build.
    #[must_use]
    pub fn mode(&self, cx: &App) -> ImportMode {
        ImportMode::effective(self.chosen_mode, self.has_saved_file(cx))
    }

    fn has_saved_file(&self, cx: &App) -> bool {
        self.store
            .read(cx)
            .build()
            .is_some_and(|b| b.session.active_build_name.is_some())
    }

    /// Shows the mode in effect, and whether "Import to this build" is available.
    pub(super) fn sync_mode(&mut self, cx: &mut Context<Self>) {
        let has_saved_file = self.has_saved_file(cx);
        let index = self.mode(cx).index();
        self.mode_select.update(cx, |select, cx| {
            if self.mode_entries_saved != Some(has_saved_file) {
                select.set_entries(ImportMode::entries(has_saved_file), cx);
            }
            if select.selected_index() != Some(index) {
                select.set_selected(Some(index), cx);
            }
        });
        self.mode_entries_saved = Some(has_saved_file);
    }

    pub(super) fn on_mode_event(
        &mut self,
        _: Entity<Select>,
        event: &SelectEvent,
        cx: &mut Context<Self>,
    ) {
        if let SelectEvent::Change(index) = event
            && let Some(&mode) = ImportMode::ALL.get(*index)
        {
            self.choose_mode(mode, cx);
        }
    }

    pub(super) fn on_code_event(
        &mut self,
        _: Entity<ImportCodeBox>,
        event: &ImportCodeEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            ImportCodeEvent::Submit => self.submit_import(cx),
            ImportCodeEvent::Read(imported) => {
                if let Some(mode) = self.submitted_mode.take() {
                    self.send(imported.clone(), mode, cx);
                }
            }
        }
    }

    /// Chooses where the import box sends a build.
    pub fn choose_mode(&mut self, mode: ImportMode, cx: &mut Context<Self>) {
        self.chosen_mode = Some(mode);
        self.sync_mode(cx);
        cx.notify();
    }

    /// Reads the import box, as upstream Import and Enter in the box do.
    pub fn submit_import(&mut self, cx: &mut Context<Self>) {
        if !self.code_box.read(cx).can_import() {
            return;
        }
        self.pick_error = None;
        self.submitted_mode = Some(self.mode(cx));
        self.code_box.update(cx, ImportCodeBox::read);
        cx.notify();
    }

    /// Sends a pasted or downloaded build to the import mode.
    fn send(&mut self, imported: ImportedCode, mode: ImportMode, cx: &mut Context<Self>) {
        self.sender_notice = None;
        match mode {
            ImportMode::Active => self.confirming = Some(imported),
            ImportMode::New => cx.emit(ImportTabEvent::Import(ImportRequest {
                code: imported.code,
                target: ImportTarget::New,
                import_link: imported.import_link,
            })),
            ImportMode::Comparison => {
                let tab = cx.weak_entity();
                self.store.update(cx, |store, cx| {
                    store.add_imported_comparison(
                        imported.code,
                        move |ok, cx| {
                            if ok {
                                let _ = tab.update(cx, |tab, cx| {
                                    tab.sender_notice = Some(COMPARED.into());
                                    cx.notify();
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

    /// Answers the question before an import to the active build: `true` imports.
    pub fn answer_import(&mut self, import: bool, cx: &mut Context<Self>) {
        if import {
            self.confirm_import(cx);
        } else {
            self.confirming = None;
            cx.notify();
        }
    }

    fn confirm_import(&mut self, cx: &mut Context<Self>) {
        if let Some(imported) = self.confirming.take() {
            cx.emit(ImportTabEvent::Import(ImportRequest {
                code: imported.code,
                target: ImportTarget::Active,
                import_link: imported.import_link,
            }));
        }
        cx.notify();
    }

    pub(super) fn render_import_form(&self, cx: &Context<Self>) -> impl IntoElement {
        let code = self.code_box.read(cx);
        let fetching = code.fetching();
        let can_import = code.can_import();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.code_box.clone())
            .child(
                actions_row()
                    .child(div().w(px(168.)).child(self.mode_select.clone()))
                    .child(
                        Button::new("import-submit", import_label(fetching))
                            .disabled(!can_import)
                            .on_click(cx.listener(|this, _, _, cx| this.submit_import(cx))),
                    ),
            )
            .when_some(self.sender_notice.clone(), |el, notice: SharedString| {
                el.child(info_banner(notice))
            })
    }

    /// The warning of upstream before an import replaces the data of the build.
    pub(super) fn confirm_dialog(&self, this: &WeakEntity<Self>) -> Option<AnyElement> {
        self.confirming.as_ref()?;
        let tab = this.clone();
        let close = move |cx: &mut App| {
            let _ = tab.update(cx, |tab, cx| {
                tab.confirming = None;
                cx.notify();
            });
        };
        let cancel = close.clone();
        let confirm = this.clone();
        Some(
            Modal::new("build-import-modal", "Build Import")
                .w(px(460.))
                .on_close(move |_, cx| close(cx))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .child(div().font_weight(gpui::FontWeight::BOLD).child("Warning:"))
                        .child(
                            "\u{a0}Importing to the current build will erase ALL existing data \
                             for this build.",
                        ),
                )
                .footer(
                    Button::new("build-import-confirm", "Import").on_click(move |_, _, cx| {
                        let _ = confirm.update(cx, Self::confirm_import);
                    }),
                )
                .footer(
                    Button::new("build-import-cancel", "Cancel")
                        .on_click(move |_, _, cx| cancel(cx)),
                )
                .into_any_element(),
        )
    }
}
