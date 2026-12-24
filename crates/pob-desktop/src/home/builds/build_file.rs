//! A build file for the import panel: the native file prompt, and a file that the user drops on
//! the page. The panel reads the text of the file in the same way as a pasted code.

use std::path::PathBuf;

use gpui::{Context, ExternalPaths, Task};
use pob_session::SessionError;

use super::BuildsHome;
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
                Ok(Some(path)) => home.read_file(path, cx),
                Ok(None) => {}
                Err(message) => {
                    home.show_file_error(format!("Couldn't open the file picker: {message}"), cx);
                }
            });
        }));
    }

    /// Reads the first of the files that the user dropped on the page.
    pub(super) fn read_dropped_file(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if !self.state.busy
            && let Some(path) = paths.paths().first()
        {
            self.read_file(path.clone(), cx);
        }
    }

    /// Puts the text of the file at `path` in the import panel.
    fn read_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let read: Task<Result<String, SessionError>> = cx.background_executor().spawn(async move {
            std::fs::read_to_string(&path)
                .map_err(|source| SessionError::ReadBuildFile { path, source })
        });
        self.file_task = Some(cx.spawn(async move |this, cx| {
            let text = read.await;
            let _ = this.update(cx, |home, cx| match text {
                Ok(text) => {
                    home.state.banner = None;
                    let code_box = home.import.read(cx).code_box().clone();
                    code_box.update(cx, |code_box, cx| code_box.set_text(&text, cx));
                    cx.notify();
                }
                Err(err) => home.show_file_error(err.to_string(), cx),
            });
        }));
    }

    fn show_file_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.state.show_error(message);
        cx.notify();
    }
}
