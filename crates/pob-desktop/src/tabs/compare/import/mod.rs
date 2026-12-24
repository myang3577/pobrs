//! The dialog that adds a build to compare with: a code, a link, a file, or a saved build.

mod folder;

use std::path::PathBuf;

use gpui::{
    AppContext, Context, Entity, EventEmitter, Focusable, IntoElement, Render, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_session::edit::sets::compare::CompareView;
use pob_session::{BuildSession, SessionError};
use rubigo::{Button, IconName, Modal, TextInput, TextInputEvent, Theme};

use self::folder::{FolderEvent, FolderList};
use super::ComparedBuilds;
use super::bars::probe;
use crate::widgets::form;
use crate::windows::prompts::prompt_for_file;

/// Width of the popup, for the 28 rem of its form.
const POPUP_WIDTH: f32 = 480.;

/// Emitted when the popup closes, after an import or a cancel.
pub(crate) struct ImportCompareClosed;

/// The popup that adds a build to the compared builds.
pub(crate) struct ImportCompare {
    model: Entity<ComparedBuilds>,
    game: Game,
    input: Entity<TextInput>,
    name: Entity<TextInput>,
    /// The status line: "Downloading…" or the error of the last import.
    state: Option<SharedString>,
    folder: Option<Entity<FolderList>>,
    task: Option<Task<()>>,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<ImportCompareClosed> for ImportCompare {}

/// The name of the import, or `fallback` for an empty name.
fn name_or(name: &str, fallback: String) -> String {
    let name = name.trim();
    if name.is_empty() {
        fallback
    } else {
        name.to_owned()
    }
}

impl ImportCompare {
    /// The popup for the builds of `game`, with the code field focused.
    pub(crate) fn new(
        model: Entity<ComparedBuilds>,
        game: Game,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(window, cx).aria_label("Build code or link"));
        let name = cx.new(|cx| {
            TextInput::new(window, cx)
                .aria_label("Name")
                .placeholder("Name (optional)")
        });
        let submit = |this: &mut Self,
                      _: Entity<TextInput>,
                      event: &TextInputEvent,
                      cx: &mut Context<Self>| match event {
            TextInputEvent::Submit => this.import(cx),
            TextInputEvent::Cancel => Self::close(cx),
            TextInputEvent::Change => {}
        };
        let subscriptions = vec![cx.subscribe(&input, submit), cx.subscribe(&name, submit)];
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            model,
            game,
            input,
            name,
            state: None,
            folder: None,
            task: None,
            subscriptions,
        }
    }

    fn close(cx: &mut Context<Self>) {
        cx.emit(ImportCompareClosed);
    }

    /// Adds the build of the command and closes, or shows the error of the command.
    fn add(
        &mut self,
        command: impl FnOnce(&BuildSession) -> Result<CompareView, SessionError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let popup = cx.weak_entity();
        self.model.update(cx, |model, cx| {
            model.run_then(
                command,
                move |result, cx| {
                    let _ = popup.update(cx, |popup, cx| match result {
                        Ok(()) => cx.emit(ImportCompareClosed),
                        Err(message) => {
                            popup.state = Some(message.into());
                            cx.notify();
                        }
                    });
                },
                cx,
            );
        });
    }

    /// Imports the code or the build site link of the field, as upstream "Import" does.
    fn import(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let name = self.name.read(cx).text().to_string();
        let find = {
            let text = text.clone();
            let model = self.model.read(cx);
            model.session().read(cx).query(
                move |session| Ok(session.find_build_link(&text).ok().flatten()),
                cx,
            )
        };
        self.task = Some(cx.spawn(async move |popup, cx| {
            let link = find.await.ok().flatten();
            let _ = popup.update(cx, |popup, cx| {
                popup.task = None;
                let Some(link) = link else {
                    let label = name_or(&name, "Imported build".to_owned());
                    popup.add(move |session| session.add_compared_build(&text, &label), cx);
                    return;
                };
                popup.state = Some("Downloading…".into());
                let label = name_or(&name, format!("Imported from {}", link.site));
                popup.add(
                    move |session| {
                        let code = session.download_build_link(&text)?;
                        session.add_compared_build(&code, &label)
                    },
                    cx,
                );
                cx.notify();
            });
        }));
    }

    /// Adds the build of an XML file that the user picks, with the name of the file.
    fn choose_file(&mut self, cx: &mut Context<Self>) {
        let picked = prompt_for_file("Choose a build file", cx);
        self.task = Some(cx.spawn(async move |popup, cx| {
            let picked = picked.await;
            let _ = popup.update(cx, |popup, cx| {
                popup.task = None;
                match picked {
                    Ok(Some(path)) => popup.add_file(path, cx),
                    Ok(None) => {}
                    Err(message) => {
                        popup.state =
                            Some(format!("Couldn't open the file picker: {message}").into());
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn add_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_string();
        let stem = path
            .file_stem()
            .map_or_default(|stem| stem.to_string_lossy().into_owned());
        let label = name_or(&name, stem);
        self.add(
            move |session| {
                let text = std::fs::read_to_string(&path)
                    .map_err(|source| SessionError::ReadBuildFile { path, source })?;
                session.add_compared_build(&text, &label)
            },
            cx,
        );
    }

    /// Shows the folder list, as upstream "Import from Folder" does.
    fn open_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = None;
        let session = self.model.read(cx).session().clone();
        let folder = cx.new(|cx| FolderList::new(self.game, &session, window, cx));
        let subscription = cx.subscribe(&folder, |popup, _, event, cx| match event {
            FolderEvent::Open(path) => {
                let path = path.clone();
                popup.add(move |session| session.add_compared_saved_build(&path), cx);
            }
            FolderEvent::Close => Self::close(cx),
        });
        self.subscriptions.push(subscription);
        self.folder = Some(folder);
        cx.notify();
    }

    fn render_form(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.8))
                    .child("Paste a build code or a link.")
                    .child(probe("compare-import-code", self.input.clone())),
            )
            .child(probe("compare-import-name", self.name.clone()))
            .when_some(self.state.clone(), |form, state| {
                form.child(probe(
                    "compare-import-state",
                    div().text_size(theme.text.compact).child(state),
                ))
            })
            .child(
                form::actions_row()
                    .child(probe(
                        "compare-import-submit",
                        Button::new("compare-import-submit", "Add")
                            .primary()
                            .compact()
                            .on_click(cx.listener(|popup, _, _, cx| popup.import(cx))),
                    ))
                    .child(probe(
                        "compare-import-folder",
                        Button::new("compare-import-folder", "Saved builds")
                            .icon(IconName::FolderOpen)
                            .compact()
                            .on_click(cx.listener(|popup, _, window, cx| {
                                popup.open_folder(window, cx);
                            })),
                    ))
                    .child(
                        Button::new("compare-import-file", "Choose a file")
                            .icon(IconName::File)
                            .compact()
                            .on_click(cx.listener(|popup, _, _, cx| popup.choose_file(cx))),
                    )
                    .child(probe(
                        "compare-import-cancel",
                        Button::new("compare-import-cancel", "Cancel")
                            .compact()
                            .on_click(cx.listener(|_, _, _, cx| Self::close(cx))),
                    )),
            )
    }
}

impl Render for ImportCompare {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let close = cx.entity().downgrade();
        let on_close = move |_: &mut Window, cx: &mut gpui::App| {
            let _ = close.update(cx, |_, cx| cx.emit(ImportCompareClosed));
        };
        if let Some(folder) = &self.folder {
            let state = self.state.clone();
            return Modal::new("compare-import-folder-modal", "Saved builds")
                .close_button(false)
                .w(px(POPUP_WIDTH))
                .on_close(on_close)
                .child(folder.clone())
                .when_some(state, |modal, state| {
                    modal.child(probe("compare-import-state", div().child(state)))
                })
                .into_any_element();
        }
        Modal::new("compare-import-modal", "Add a build to compare")
            .w(px(POPUP_WIDTH))
            .on_close(on_close)
            .child(self.render_form(cx))
            .into_any_element()
    }
}
