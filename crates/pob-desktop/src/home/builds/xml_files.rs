//! Native `Open XML file…` and `Save XML file…` file-prompt flows for [`super::BuildsHome`].

use std::future::Future;
use std::path::PathBuf;

use gpui::{App, Context, PathPromptOptions};

use super::{BuildsHome, BuildsHomeEvent};
use crate::session::SessionController;
use crate::widgets::document_list::ListBanner;
use crate::widgets::document_list::rules::name_of;

type TransferDone = Box<dyn FnOnce(Result<String, String>, &mut App)>;

impl BuildsHome {
    /// Opens the native file picker for `Open XML file…`.
    pub fn open_xml_file(&mut self, cx: &mut Context<Self>) {
        if self.state.busy {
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
        if self.state.busy || self.session.read(cx).build().is_none() {
            return;
        }
        let dir = self.session.read(cx).build_session().library().builds_dir();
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
            let _ = this.update(cx, |home, cx| {
                home.finish_path_prompt(picked, is_open, cx);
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
            Ok(Some(path)) if is_open => cx.emit(BuildsHomeEvent::OpenXml(path)),
            Ok(Some(path)) => self.export_xml_path(path, cx),
            Ok(None) => {}
            Err(message) => {
                self.state.banner = Some(ListBanner {
                    is_error: true,
                    message: format!("Couldn't open the file picker: {message}"),
                });
                cx.notify();
            }
        }
    }

    /// Imports the build file at `path` while the home stays open: the home closes when the build
    /// imports, and shows the error when it does not.
    pub(crate) fn import_xml_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.run_xml_transfer(true, cx, move |session, on_done, cx| {
            session.import_build_file(path, false, on_done, cx);
        });
    }

    fn export_xml_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.run_xml_transfer(false, cx, move |session, on_done, cx| {
            session.export_build_file(path, on_done, cx);
        });
    }

    /// Runs an XML import or export. A successful import leaves the home for the imported build;
    /// every other result shows its banner.
    fn run_xml_transfer(
        &mut self,
        leaves_on_success: bool,
        cx: &mut Context<Self>,
        dispatch: impl FnOnce(&mut SessionController, TransferDone, &mut Context<SessionController>),
    ) {
        self.state.busy = true;
        self.state.banner = None;
        let weak = cx.entity().downgrade();
        let on_done: TransferDone = Box::new(move |result, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.state.busy = false;
                match result {
                    Ok(_) if leaves_on_success => {
                        cx.emit(BuildsHomeEvent::Back);
                        return;
                    }
                    Ok(message) => {
                        this.state.banner = Some(ListBanner {
                            is_error: false,
                            message,
                        });
                    }
                    Err(message) => {
                        this.state.banner = Some(ListBanner {
                            is_error: true,
                            message,
                        });
                    }
                }
                cx.notify();
            });
        });
        self.session
            .update(cx, |session, cx| dispatch(session, on_done, cx));
        cx.notify();
    }
}
