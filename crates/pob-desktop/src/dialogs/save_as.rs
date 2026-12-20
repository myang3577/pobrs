//! `Save As` modal with duplicate-name validation and inline folder browser.

use gpui::{
    App, Context, Div, ElementId, Entity, EventEmitter, Focusable, IntoElement, ParentElement,
    Render, SharedString, Stateful, Styled, Subscription, Task, Window, div, prelude::*, px,
};
use pob_build::{SavedBuildList, SavedFolderEntry};
use rubigo::{
    Button, Modal, Select, SelectEntry, SelectEvent, SelectPlacement, TextInput, TextInputEvent,
    Theme,
};

use crate::dialogs::form_helpers::labeled_field;
use crate::dialogs::sets::render_error_box;
use crate::home::builds::rules::BUILDS_FOLDER_NAME;
use crate::session::SessionController;
use crate::widgets::colors;
use crate::widgets::document_list::rules::{
    NAME_SEPARATOR_HINT, compare_natural, folder_of, has_separator, join_path, name_of,
};

/// Events emitted by [`SaveAsModal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveAsEvent {
    /// Active build was saved.
    Saved,
    /// Dialog closed without saving.
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FolderSort {
    Name,
    Edited,
}

/// The `Save` / `Save As` dialog: a build name and a folder of the saved-builds library.
pub struct SaveAsModal {
    session: Entity<SessionController>,
    title: &'static str,
    list: SavedBuildList,
    loaded: bool,
    folder: String,
    sort: FolderSort,
    creating_folder: bool,
    busy: bool,
    error: Option<String>,
    name_input: Entity<TextInput>,
    new_folder_input: Entity<TextInput>,
    sort_select: Entity<Select>,
    _load_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<SaveAsEvent> for SaveAsModal {}

impl SaveAsModal {
    /// Opens `Save As` (or `Save` when the active build is unnamed).
    pub fn new(
        session: Entity<SessionController>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let active_name = session
            .read(cx)
            .build()
            .and_then(|b| b.session.active_build_name.clone());
        let title = if active_name.is_none() {
            "Save"
        } else {
            "Save As"
        };
        let initial_name = active_name.as_deref().map_or_default(name_of).to_owned();
        let initial_folder = active_name.as_deref().map_or_default(folder_of).to_owned();

        let (name_input, new_folder_input, sort_select, subscriptions) =
            init_save_as_controls(initial_name, window, cx);
        let load_task = spawn_saved_list(&session, cx);

        Self {
            session,
            title,
            list: SavedBuildList::default(),
            loaded: false,
            folder: initial_folder,
            sort: FolderSort::Name,
            creating_folder: false,
            busy: false,
            error: None,
            name_input,
            new_folder_input,
            sort_select,
            _load_task: Some(load_task),
            _subscriptions: subscriptions,
        }
    }

    /// Current build name input text.
    #[must_use]
    pub fn name(&self, cx: &App) -> String {
        self.name_input.read(cx).text().to_string()
    }

    /// Sets the build name input text.
    pub fn set_name(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.name_input
            .update(cx, |input, cx| input.set_text(value, cx));
        cx.notify();
    }

    /// Currently selected target folder path (`""` at root).
    #[must_use]
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Whether the saved builds list has finished loading.
    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Current error alert message, if any.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Whether the current build name collides (case-insensitively) with an existing build in the
    /// target folder.
    #[must_use]
    pub fn is_duplicate(&self, cx: &App) -> bool {
        let trimmed = self.name_input.read(cx).text().trim().to_owned();
        if trimmed.is_empty() || has_separator(&trimmed) {
            return false;
        }
        let target = join_path(&self.folder, &trimmed).to_lowercase();
        self.list
            .builds
            .iter()
            .any(|entry| entry.path.to_lowercase() == target)
    }

    /// Whether the `Save` button is enabled.
    #[must_use]
    pub fn can_submit(&self, cx: &App) -> bool {
        if self.busy || !self.loaded {
            return false;
        }
        let raw = self.name_input.read(cx).text();
        let trimmed = raw.trim();
        !trimmed.is_empty() && !has_separator(trimmed) && !self.is_duplicate(cx)
    }

    /// Toggles the inline new-folder input row.
    pub fn open_new_folder(&mut self, cx: &mut Context<Self>) {
        self.creating_folder = !self.creating_folder;
        self.new_folder_input
            .update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    /// Sets the inline new-folder input text.
    pub fn set_new_folder_name(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.new_folder_input
            .update(cx, |input, cx| input.set_text(value, cx));
        cx.notify();
    }

    /// Creates the folder in `new_folder_input` and navigates into it on success.
    pub fn submit_new_folder(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let trimmed = self.new_folder_input.read(cx).text().trim().to_owned();
        if trimmed.is_empty() || has_separator(&trimmed) {
            return;
        }
        let next_path = join_path(&self.folder, &trimmed);
        self.busy = true;
        self.error = None;
        let weak = cx.entity().downgrade();
        let target = next_path.clone();
        self.session.update(cx, |session, cx| {
            session.create_saved_folder(
                next_path,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.busy = false;
                        match result {
                            Ok(list) => {
                                this.list = list;
                                this.loaded = true;
                                this.folder = target;
                                this.creating_folder = false;
                                this.new_folder_input.update(cx, |f, cx| f.set_text("", cx));
                            }
                            Err(err) => this.error = Some(err),
                        }
                        cx.notify();
                    });
                },
                cx,
            );
        });
        cx.notify();
    }

    /// Saves the active build under `join_path(folder, name)` and closes the modal on success.
    pub fn submit_save(&mut self, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let trimmed = self.name_input.read(cx).text().trim().to_owned();
        let target = join_path(&self.folder, &trimmed);
        self.busy = true;
        self.error = None;
        let weak = cx.entity().downgrade();
        self.session.update(cx, |session, cx| {
            session.save_build(
                target,
                move |result, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.busy = false;
                        match result {
                            Ok(_) => cx.emit(SaveAsEvent::Saved),
                            Err(err) => {
                                this.error = Some(err);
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

    fn visible_folders(&self) -> Vec<SavedFolderEntry> {
        let mut children: Vec<SavedFolderEntry> = self
            .list
            .folders
            .iter()
            .filter(|entry| folder_of(&entry.path) == self.folder)
            .cloned()
            .collect();
        children.sort_by(|left, right| {
            let primary = match self.sort {
                FolderSort::Name => std::cmp::Ordering::Equal,
                FolderSort::Edited => right.modified.unwrap_or(0).cmp(&left.modified.unwrap_or(0)),
            };
            primary.then_with(|| compare_natural(&left.path, &right.path))
        });
        children
    }

    fn render_folder_list(&self, cx: &Context<Self>) -> Stateful<Div> {
        let theme = Theme::get(cx);
        let folders = self.visible_folders();
        let mut list = div()
            .id("save-as-folder-list")
            .flex()
            .flex_col()
            .min_h(px(84.))
            .max_h(px(196.))
            .overflow_y_scroll()
            .border_1()
            .border_color(colors::border())
            .bg(theme.colors.background);

        if !self.folder.is_empty() {
            let parent = folder_of(&self.folder).to_owned();
            list = list.child(Self::render_folder_row(
                "save-as-folder-parent",
                "..",
                parent,
                cx,
            ));
        }

        for (index, entry) in folders.iter().enumerate() {
            let label = format!(">> {}", name_of(&entry.path));
            let id = ElementId::Name(format!("save-as-folder-{index}").into());
            list = list.child(Self::render_folder_row(id, label, entry.path.clone(), cx));
        }
        list
    }

    fn render_folder_row(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        target_path: String,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let theme = Theme::get(cx);
        div()
            .id(id)
            .px(px(6.))
            .py(px(3.))
            .border_b_1()
            .border_color(colors::border())
            .text_size(theme.text.compact)
            .text_color(theme.colors.text)
            .cursor_pointer()
            .hover(|s| s.bg(theme.controls.button.bg.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.folder.clone_from(&target_path);
                cx.notify();
            }))
            .child(label.into())
    }

    fn render_new_folder_row(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let raw = self.new_folder_input.read(cx).text().to_string();
        let trimmed = raw.trim();
        let bad_folder = has_separator(trimmed);
        let can_create = !self.busy && !trimmed.is_empty() && !bad_folder;

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(div().flex_1().child(self.new_folder_input.clone()))
            .child(
                Button::new("save-as-create-folder", "Create")
                    .compact()
                    .text_size(theme.text.compact)
                    .disabled(!can_create)
                    .on_click(cx.listener(|this, _, _, cx| this.submit_new_folder(cx))),
            )
            .when(bad_folder, |row| {
                row.child(
                    div()
                        .w_full()
                        .text_size(theme.text.small)
                        .text_color(theme.colors.text_muted)
                        .child(NAME_SEPARATOR_HINT),
                )
            })
    }

    fn render_folder_browser(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let folder_label = if self.folder.is_empty() {
            format!("Folder: {BUILDS_FOLDER_NAME}")
        } else {
            format!("Folder: {BUILDS_FOLDER_NAME}/{}", self.folder)
        };

        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(theme.text.compact)
                            .text_color(theme.colors.text_muted)
                            .child(folder_label),
                    )
                    .child(
                        Button::new("save-as-new-folder-btn", "New Folder...")
                            .compact()
                            .text_size(theme.text.compact)
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.open_new_folder(cx))),
                    )
                    .child(
                        div()
                            .ml_auto()
                            .min_w(px(155.))
                            .child(self.sort_select.clone()),
                    ),
            )
            .when(self.creating_folder, |el| {
                el.child(self.render_new_folder_row(cx))
            })
            .child(self.render_folder_list(cx))
    }
}

fn init_save_as_controls(
    initial_name: String,
    window: &mut Window,
    cx: &mut Context<SaveAsModal>,
) -> (
    Entity<TextInput>,
    Entity<TextInput>,
    Entity<Select>,
    Vec<Subscription>,
) {
    let name_input = cx.new(|cx| {
        let mut input = TextInput::new(window, cx);
        input.set_text(initial_name, cx);
        input.select_all_text(cx);
        input
    });
    let new_folder_input = cx.new(|cx| {
        TextInput::new(window, cx)
            .placeholder("Folder name")
            .compact()
    });
    let sort_select = cx.new(|cx| {
        Select::new(
            "save-as-folder-sort",
            vec![
                SelectEntry::option("Sort By Name"),
                SelectEntry::option("Sort By Last Edited"),
            ],
            cx,
        )
        .aria_label("Sort folders")
        .placement(SelectPlacement::Below)
        .compact()
        .selected(Some(0))
    });

    let subscriptions = vec![
        cx.subscribe_in(&name_input, window, |this, _, event, _, cx| match *event {
            TextInputEvent::Change => cx.notify(),
            TextInputEvent::Submit => this.submit_save(cx),
            TextInputEvent::Cancel => cx.emit(SaveAsEvent::Cancel),
        }),
        cx.subscribe_in(
            &new_folder_input,
            window,
            |this, _, event, _, cx| match *event {
                TextInputEvent::Change => cx.notify(),
                TextInputEvent::Submit => this.submit_new_folder(cx),
                TextInputEvent::Cancel => {
                    this.creating_folder = false;
                    cx.notify();
                }
            },
        ),
        cx.subscribe(&sort_select, |this, _, event: &SelectEvent, cx| {
            if let SelectEvent::Change(ix) = *event {
                this.sort = if ix == 1 {
                    FolderSort::Edited
                } else {
                    FolderSort::Name
                };
                cx.notify();
            }
        }),
    ];
    (name_input, new_folder_input, sort_select, subscriptions)
}

fn spawn_saved_list(
    session: &Entity<SessionController>,
    cx: &mut Context<SaveAsModal>,
) -> Task<()> {
    let query = session.read(cx).query_saved_builds(cx);
    cx.spawn(async move |this, cx| {
        let outcome = query.await;
        let _ = this.update(cx, |modal, cx| {
            if let Ok(entries) = outcome {
                modal.list = entries;
                modal.loaded = true;
            } else if let Err(failure) = outcome {
                modal.error = Some(failure.to_string());
            }
            cx.notify();
        });
    })
}

impl Render for SaveAsModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let raw = self.name_input.read(cx).text().to_string();
        let trimmed = raw.trim();
        let separated = has_separator(trimmed);
        let duplicate = self.is_duplicate(cx);
        let can_save = self.can_submit(cx);
        let close_esc = cx.entity().downgrade();
        let close_cancel = cx.entity().downgrade();
        let save_ent = cx.entity().downgrade();

        let mut modal = Modal::new("save-as-modal", self.title)
            .w(px(720.))
            .initial_focus(self.name_input.focus_handle(cx))
            .on_close(move |_, cx| {
                let _ = close_esc.update(cx, |_, cx| cx.emit(SaveAsEvent::Cancel));
            })
            .child(labeled_field(
                "Enter new build name:",
                self.name_input.clone(),
                cx,
            ));

        if separated {
            modal = modal.child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(NAME_SEPARATOR_HINT),
            );
        } else if duplicate {
            modal = modal.child(
                div()
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child("A build with that name already exists in this folder."),
            );
        }

        if let Some(err) = &self.error {
            modal = modal.child(render_error_box(err, cx));
        }

        modal
            .child(self.render_folder_browser(cx))
            .footer(
                Button::new("save-as-submit", "Save")
                    .disabled(!can_save)
                    .on_click(move |_, _, cx| {
                        let _ = save_ent.update(cx, Self::submit_save);
                    }),
            )
            .footer(
                Button::new("save-as-cancel", "Cancel").on_click(move |_, _, cx| {
                    let _ = close_cancel.update(cx, |_, cx| cx.emit(SaveAsEvent::Cancel));
                }),
            )
    }
}
