//! The user folder section of [`super::BuildsHome`]: the folder of the builds, `Change folder…`,
//! which switches to another folder and moves no file, and `Import upstream builds…`.

use std::future::Future;
use std::path::PathBuf;

use gpui::{Context, Div, FontWeight, ParentElement, Styled, div, px};
use pob_session::library::upstream::UpstreamFolder;
use pob_session::settings::UserFolder;
use rubigo::{Button, Theme};

use super::BuildsHome;
use crate::widgets::colors;
use crate::widgets::document_list::ListBanner;
use crate::windows;
use crate::windows::user_folder::{prompt_for_folder, upstream_sources};

impl BuildsHome {
    /// Waits for the folder prompt `picked`, runs `work` with the picked value on the background
    /// executor, and gives its result to `finish`. A cancel of the prompt ends with nothing.
    fn after_prompt<P: Send + 'static, T: Send + 'static>(
        &mut self,
        picked: impl Future<Output = Result<Option<P>, String>> + 'static,
        work: impl FnOnce(P) -> Result<T, String> + Send + 'static,
        finish: impl FnOnce(&mut Self, Result<T, String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.banner = None;
        cx.notify();
        self.file_task = Some(cx.spawn(async move |this, cx| {
            let result = match picked.await {
                Ok(Some(value)) => Some(
                    cx.background_executor()
                        .spawn(async move { work(value) })
                        .await,
                ),
                Ok(None) => None,
                Err(message) => Some(Err(format!("The folder dialog failed: {message}"))),
            };
            let _ = this.update(cx, |home, cx| {
                home.busy = false;
                if let Some(result) = result {
                    finish(home, result, cx);
                }
                cx.notify();
            });
        }));
    }

    fn show_error(&mut self, message: String) {
        self.banner = Some(ListBanner {
            is_error: true,
            message,
        });
    }

    /// Asks for another user folder and uses it for all windows. The files of both folders stay
    /// where they are.
    pub fn change_user_folder(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let prompt = prompt_for_folder("Choose the folder for your builds and settings", cx);
        let session = self.session.read(cx).build_session().clone();
        let location = windows::user_folder_location(cx);
        let work = move |dir: PathBuf| {
            let folder = UserFolder::open(&dir).map_err(|err| err.to_string())?;
            let changed = session
                .change_user_folder(&folder, &location)
                .map_err(|err| err.to_string())?;
            Ok(changed.then_some(folder))
        };
        self.after_prompt(
            prompt,
            work,
            |home, changed, cx| match changed {
                Ok(Some(folder)) => {
                    home.banner = Some(ListBanner {
                        is_error: false,
                        message: format!(
                            "pobrs now uses the folder {}. Save the open builds to keep them in \
                             this folder.",
                            folder.root().display()
                        ),
                    });
                    // Each window, this one too, then shows the new folder.
                    cx.defer(windows::reload_libraries);
                }
                Ok(None) => home.reload_list(cx),
                Err(message) => home.show_error(message),
            },
            cx,
        );
    }

    /// Shows the builds of `folder` from its top folder.
    pub(super) fn show_user_folder(&mut self, folder: UserFolder, cx: &mut Context<Self>) {
        self.user_folder = folder;
        self.query.folder.clear();
        self.selected = None;
        self.pending = None;
        self.clipboard = None;
        self.reload_list(cx);
    }

    /// Copies the builds and shared items of upstream Path of Building into the user folder.
    pub fn import_upstream(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let sources = upstream_sources(cx);
        let library = self.session.read(cx).build_session().library().clone();
        self.after_prompt(
            sources,
            move |sources: Vec<UpstreamFolder>| Ok(library.import_upstream(&sources)),
            |home, report, cx| {
                match report {
                    Ok(report) => {
                        home.banner = Some(ListBanner {
                            is_error: !report.errors.is_empty(),
                            message: report.summary(),
                        });
                    }
                    Err(message) => home.show_error(message),
                }
                home.reload_list(cx);
            },
            cx,
        );
    }

    pub(super) fn render_user_folder(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(12.))
            .border_t_1()
            .border_color(colors::border())
            .text_size(theme.text.compact)
            .child(
                div()
                    .text_size(theme.text.size)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text)
                    .child("Builds folder"),
            )
            .child(
                div()
                    .min_w_0()
                    .text_color(theme.colors.text_muted)
                    .child(format!("{}", self.user_folder.root().display())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        Button::new("builds-change-folder", "Change folder\u{2026}")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.change_user_folder(cx))),
                    )
                    .child(
                        Button::new("builds-import-upstream", "Import upstream builds\u{2026}")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.import_upstream(cx))),
                    ),
            )
    }
}
