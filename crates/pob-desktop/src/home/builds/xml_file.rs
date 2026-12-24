//! A build file that the user opens from the Builds page: the native file prompt, and a file that
//! the user drops on the page.

use std::path::PathBuf;

use gpui::{Context, ExternalPaths};

use super::{BuildsHome, BuildsHomeEvent};
use crate::windows::prompts::prompt_for_file;

impl BuildsHome {
    /// Opens the native file prompt for a build XML file or a planner file.
    pub fn choose_file(&mut self, cx: &mut Context<Self>) {
        if self.state.busy {
            return;
        }
        let picked = prompt_for_file("Open build file", cx);
        self.file_task = Some(cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |home, cx| match picked {
                Ok(Some(path)) => cx.emit(BuildsHomeEvent::OpenXml(path)),
                Ok(None) => {}
                Err(message) => {
                    home.state
                        .show_error(format!("Couldn't open the file picker: {message}"));
                    cx.notify();
                }
            });
        }));
    }

    /// Opens the first of the files that the user dropped on the page.
    pub(super) fn open_dropped_file(&self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if !self.state.busy
            && let Some(path) = paths.paths().first()
        {
            cx.emit(BuildsHomeEvent::OpenXml(path.clone()));
        }
    }

    /// Imports the build file at `path` while the page stays open: the page closes when the build
    /// imports, and shows the error when it does not.
    pub(crate) fn import_xml_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.state.busy = true;
        self.state.banner = None;
        let page = cx.weak_entity();
        self.session.update(cx, |session, cx| {
            session.import_build_file(
                path,
                false,
                move |result, cx| {
                    let _ = page.update(cx, |home, cx| {
                        home.state.busy = false;
                        match result {
                            Ok(_) => cx.emit(BuildsHomeEvent::Back),
                            Err(message) => {
                                home.state.show_error(message);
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
}
