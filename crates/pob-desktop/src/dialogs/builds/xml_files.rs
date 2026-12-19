//! Native `Open XML file…` and `Save XML file…` file-prompt flows for [`super::BuildsModal`].

use std::future::Future;
use std::path::PathBuf;

use gpui::{App, Context, Div, ParentElement, PathPromptOptions, Styled, div, px};
use rubigo::{Button, Theme};

use super::rules::name_of;
use super::{BuildsModal, BuildsModalEvent, DialogBanner};
use crate::session::SessionController;

type TransferDone = Box<dyn FnOnce(Result<String, String>, &mut App)>;

impl BuildsModal {
    /// Opens the native file picker for `Open XML file…`.
    pub fn open_xml_file(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open build XML file".into()),
        });
        self.spawn_path_prompt(
            true,
            async move {
                receiver
                    .await
                    .map_err(|err| err.to_string())
                    .and_then(|res| res.map_err(|err| err.to_string()))
                    .map(|opt| opt.and_then(|paths| paths.into_iter().next()))
            },
            cx,
        );
    }

    /// Opens the native save-file prompt for `Save XML file…`.
    pub fn save_xml_file(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.session.read(cx).build().is_none() {
            return;
        }
        let dir = self
            .session
            .read(cx)
            .build_session()
            .library()
            .builds_dir()
            .to_path_buf();
        let suggested = self
            .session
            .read(cx)
            .build()
            .and_then(|b| b.session.active_build_name.as_deref())
            .map(|name| format!("{}.xml", name_of(name)));
        let receiver = cx.prompt_for_new_path(&dir, suggested.as_deref());
        self.spawn_path_prompt(
            false,
            async move {
                receiver
                    .await
                    .map_err(|err| err.to_string())
                    .and_then(|res| res.map_err(|err| err.to_string()))
            },
            cx,
        );
    }

    fn spawn_path_prompt(
        &mut self,
        is_open: bool,
        fut: impl Future<Output = Result<Option<PathBuf>, String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.file_task = Some(cx.spawn(async move |this, cx| {
            let picked = fut.await;
            let _ = this.update(cx, |modal, cx| {
                modal.finish_path_prompt(picked, is_open, cx);
            });
        }));
    }

    fn finish_path_prompt(
        &mut self,
        picked: Result<Option<PathBuf>, String>,
        is_open: bool,
        cx: &mut Context<Self>,
    ) {
        match picked {
            Ok(Some(path)) if is_open => self.import_xml_path(path, cx),
            Ok(Some(path)) => self.export_xml_path(path, cx),
            Ok(None) => {}
            Err(message) => {
                self.banner = Some(DialogBanner {
                    is_error: true,
                    message: format!("The file dialog failed: {message}"),
                });
                cx.notify();
            }
        }
    }

    fn import_xml_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.session.read(cx).has_unsaved_work() {
            cx.emit(BuildsModalEvent::GuardedOpenXml(path));
            return;
        }
        self.run_xml_transfer(cx, move |session, on_done, cx| {
            session.import_build_file(path, false, on_done, cx);
        });
    }

    fn export_xml_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.run_xml_transfer(cx, move |session, on_done, cx| {
            session.export_build_file(path, on_done, cx);
        });
    }

    fn run_xml_transfer(
        &mut self,
        cx: &mut Context<Self>,
        dispatch: impl FnOnce(&mut SessionController, TransferDone, &mut Context<SessionController>),
    ) {
        self.busy = true;
        self.banner = None;
        let weak = cx.entity().downgrade();
        let on_done: TransferDone = Box::new(move |result, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.busy = false;
                this.banner = Some(match result {
                    Ok(message) => DialogBanner {
                        is_error: false,
                        message,
                    },
                    Err(message) => DialogBanner {
                        is_error: true,
                        message,
                    },
                });
                cx.notify();
            });
        });
        self.session
            .update(cx, |session, cx| dispatch(session, on_done, cx));
        cx.notify();
    }

    pub(super) fn render_xml_buttons(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let can_save = self.session.read(cx).build().is_some();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("builds-open-xml", "Open XML file\u{2026}")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(self.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.open_xml_file(cx))),
            )
            .child(
                Button::new("builds-save-xml", "Save XML file\u{2026}")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(self.busy || !can_save)
                    .on_click(cx.listener(|this, _, _, cx| this.save_xml_file(cx))),
            )
    }
}
